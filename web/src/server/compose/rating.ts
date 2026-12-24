import { and, eq, inArray, isNotNull, max } from 'drizzle-orm'
import type { Database } from '@server/db'
import { chart, chartBest, score } from '@server/db/schema'
import { createRatingService, type RatingServiceDeps } from '@server/service/domain/rating/rating.service'

export const composeRating = (db: Database, deps: Pick<RatingServiceDeps, 'loadTables'>) => {
    const ratingService = createRatingService({
        loadTables: deps.loadTables,
        db: {
            listBests: async ({ userIds }) => {
                const bestEx = db
                    .select({
                        userId: score.userId,
                        chartSha256: score.chartSha256,
                        scratchAuto: score.scratchAuto,
                        exScore: max(score.exScore).as('best_ex_score'),
                        latestAt: max(score.createdAt).as('latest_at'),
                    })
                    .from(score)
                    .where(and(eq(score.ranked, true), userIds ? inArray(score.userId, userIds) : isNotNull(score.userId)))
                    .groupBy(score.userId, score.chartSha256, score.scratchAuto)
                    .as('best_ex')
                const rows = await db
                    .select({
                        userId: chartBest.userId,
                        md5: chart.md5,
                        clear: chartBest.clear,
                        assistGrade: chartBest.assistGrade,
                        lampExScore: chartBest.exScore,
                        bestExScore: bestEx.exScore,
                        latestAt: bestEx.latestAt,
                        totalNotes: score.notes,
                        minbp: chartBest.minbp,
                        scratchAuto: chartBest.scratchAuto,
                        updatedAt: chartBest.updatedAt,
                    })
                    .from(chartBest)
                    .innerJoin(chart, eq(chart.sha256, chartBest.chartSha256))
                    .innerJoin(score, eq(score.id, chartBest.scoreId))
                    .leftJoin(
                        bestEx,
                        and(
                            eq(bestEx.userId, chartBest.userId),
                            eq(bestEx.chartSha256, chartBest.chartSha256),
                            eq(bestEx.scratchAuto, chartBest.scratchAuto),
                        ),
                    )
                    .where(and(isNotNull(chart.md5), userIds ? inArray(chartBest.userId, userIds) : undefined))
                return rows.flatMap(({ md5, updatedAt, lampExScore, bestExScore, latestAt, ...row }) =>
                    md5
                        ? [
                              {
                                  ...row,
                                  md5,
                                  exScore: Math.max(lampExScore, bestExScore ?? 0),
                                  updatedAt: Math.max(updatedAt.getTime(), latestAt?.getTime() ?? 0),
                              },
                          ]
                        : [],
                )
            },
        },
    })

    return { ratingService }
}
