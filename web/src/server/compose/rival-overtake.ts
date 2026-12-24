import { and, desc, eq, gte, inArray, max } from 'drizzle-orm'
import type { Database } from '@server/db'
import { user } from '@server/db/auth-schema'
import { chart, chartBest, rival, score } from '@server/db/schema'
import { createRivalOvertakeService, type RivalOvertakeServiceDeps } from '@server/service/domain/rival-overtake/rival-overtake.service'

export const composeRivalOvertake = (db: Database, deps: Pick<RivalOvertakeServiceDeps, 'lookupTableText'>) => {
    const rivalOvertakeService = createRivalOvertakeService({
        lookupTableText: deps.lookupTableText,
        db: {
            listRecentRivalCharts: async ({ userId, since, limit }) =>
                db
                    .select({
                        rivalId: rival.rivalId,
                        rivalLoginId: user.loginId,
                        rivalName: user.name,
                        chartSha256: score.chartSha256,
                        chartMd5: chart.md5,
                        title: chart.title,
                        artist: chart.artist,
                        scratchAuto: score.scratchAuto,
                    })
                    .from(rival)
                    .innerJoin(user, eq(user.id, rival.rivalId))
                    .innerJoin(score, and(eq(score.userId, rival.rivalId), gte(score.playedAt, since), eq(score.ranked, true)))
                    .innerJoin(
                        chartBest,
                        and(
                            eq(chartBest.userId, rival.userId),
                            eq(chartBest.chartSha256, score.chartSha256),
                            eq(chartBest.scratchAuto, score.scratchAuto),
                        ),
                    )
                    .innerJoin(chart, eq(chart.sha256, score.chartSha256))
                    .where(eq(rival.userId, userId))
                    .groupBy(rival.rivalId, user.loginId, user.name, score.chartSha256, chart.md5, chart.title, chart.artist, score.scratchAuto)
                    .orderBy(desc(max(score.playedAt)), desc(score.chartSha256))
                    .limit(limit),
            listRankedPlays: async ({ userIds, chartSha256s }) => {
                const rows = await db
                    .select({
                        userId: score.userId,
                        chartSha256: score.chartSha256,
                        scratchAuto: score.scratchAuto,
                        exScore: score.exScore,
                        playedAt: score.playedAt,
                    })
                    .from(score)
                    .where(and(inArray(score.userId, userIds), inArray(score.chartSha256, chartSha256s), eq(score.ranked, true)))
                return rows.flatMap(({ userId, ...row }) => (userId ? [{ ...row, userId }] : []))
            },
        },
    })

    return { rivalOvertakeService }
}
