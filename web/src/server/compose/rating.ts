import { and, eq, inArray, isNotNull } from 'drizzle-orm'
import type { Database } from '@server/db'
import { chart, chartBest, score } from '@server/db/schema'
import { createRatingService, type RatingServiceDeps } from '@server/service/domain/rating/rating.service'

export const composeRating = (db: Database, deps: Pick<RatingServiceDeps, 'loadTables'>) => {
    const ratingService = createRatingService({
        loadTables: deps.loadTables,
        db: {
            listBests: async ({ userIds }) => {
                const rows = await db
                    .select({
                        userId: chartBest.userId,
                        md5: chart.md5,
                        clear: chartBest.clear,
                        assistGrade: chartBest.assistGrade,
                        exScore: chartBest.exScore,
                        totalNotes: score.notes,
                        minbp: chartBest.minbp,
                        scratchAuto: chartBest.scratchAuto,
                        updatedAt: chartBest.updatedAt,
                    })
                    .from(chartBest)
                    .innerJoin(chart, eq(chart.sha256, chartBest.chartSha256))
                    .innerJoin(score, eq(score.id, chartBest.scoreId))
                    .where(and(isNotNull(chart.md5), userIds ? inArray(chartBest.userId, userIds) : undefined))
                return rows.flatMap(({ md5, updatedAt, ...row }) => (md5 ? [{ ...row, md5, updatedAt: updatedAt.getTime() }] : []))
            },
        },
    })

    return { ratingService }
}
