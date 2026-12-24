import type { RivalOvertakeOutput } from '@server/dto/rival-overtake'
import { fillBlankText, type TableTextLookup } from '@server/service/domain/chart/chart.service'

const DAY_MS = 86_400_000

/** How far back an overtake is still told. */
export const OVERTAKE_WINDOW_MS = 30 * DAY_MS

/** How many overtakes are told, latest first. */
export const OVERTAKE_LIMIT = 50

/** How many charts the rivals played lately are looked at, the latest played first, to find those that are overtakes. */
export const OVERTAKE_CANDIDATE_LIMIT = 200

/** A chart that a rival and the player both have ranked plays of, both with SCRATCH AUTO or both without, and the rival played lately. */
export type RivalChart = {
    rivalId: string
    rivalLoginId: string
    rivalName: string
    chartSha256: string
    chartMd5: string | null
    title: string | null
    artist: string | null
    scratchAuto: boolean
}

export type RankedPlay = { userId: string; chartSha256: string; scratchAuto: boolean; exScore: number; playedAt: number }

export type RivalOvertakeServiceDeps = {
    lookupTableText: TableTextLookup
    db: {
        listRecentRivalCharts: (params: { userId: string; since: number; limit: number }) => Promise<RivalChart[]>
        listRankedPlays: (params: { userIds: string[]; chartSha256s: string[] }) => Promise<RankedPlay[]>
    }
}

const playKeyOf = (play: Pick<RankedPlay, 'userId' | 'chartSha256' | 'scratchAuto'>) =>
    `${play.userId}:${play.chartSha256}:${play.scratchAuto ? 1 : 0}`

const earliestOf = (plays: readonly RankedPlay[], isEnough: (play: RankedPlay) => boolean) => {
    const times = plays.filter(isEnough).map((play) => play.playedAt)
    return times.length === 0 ? null : Math.min(...times)
}

const bestExOf = (plays: readonly RankedPlay[]) => plays.reduce((best, play) => Math.max(best, play.exScore), 0)

/**
 * The overtake that a rival's plays of a chart come to, if any: both best scores, and when the rival's first play above the player's
 * best was. It is one only when the player had already set that best by then; a rival who was ahead before the player got there did not
 * overtake anybody. The scores are the highest of the plays, not those of the stored best, which is the play with the best lamp.
 */
export const findOvertake = (own: readonly RankedPlay[], rival: readonly RankedPlay[]) => {
    const ownExScore = bestExOf(own)
    const setAt = earliestOf(own, (play) => play.exScore === ownExScore)
    const overtakenAt = earliestOf(rival, (play) => play.exScore > ownExScore)
    return setAt !== null && overtakenAt !== null && overtakenAt > setAt ? { ownExScore, rivalExScore: bestExOf(rival), overtakenAt } : null
}

/**
 * The charts on which a rival's score went past the player's lately. Nothing is stored for it: it is read from the plays,
 * so an overtake is gone once the player takes the chart back or drops the rival.
 */
export const createRivalOvertakeService = (deps: RivalOvertakeServiceDeps) => ({
    listByUserId: async (params: { userId: string; now: number }): Promise<RivalOvertakeOutput[]> => {
        const since = params.now - OVERTAKE_WINDOW_MS
        const charts = await deps.db.listRecentRivalCharts({ userId: params.userId, since, limit: OVERTAKE_CANDIDATE_LIMIT })
        if (charts.length === 0) return []
        const plays = await deps.db.listRankedPlays({
            userIds: [...new Set([params.userId, ...charts.map((played) => played.rivalId)])],
            chartSha256s: [...new Set(charts.map((played) => played.chartSha256))],
        })
        const playsOf = Map.groupBy(plays, playKeyOf)
        return charts
            .flatMap((played) => {
                const overtake = findOvertake(
                    playsOf.get(playKeyOf({ ...played, userId: params.userId })) ?? [],
                    playsOf.get(playKeyOf({ ...played, userId: played.rivalId })) ?? [],
                )
                if (!overtake || overtake.overtakenAt < since) return []
                const text = fillBlankText(
                    { md5: played.chartMd5 ?? '', title: played.title ?? '', artist: played.artist ?? '' },
                    deps.lookupTableText,
                )
                return [
                    {
                        player: { id: played.rivalLoginId, name: played.rivalName },
                        chart: { md5: text.md5, sha256: played.chartSha256, title: text.title, artist: text.artist },
                        ex_score: overtake.rivalExScore,
                        your_ex_score: overtake.ownExScore,
                        scratch_auto: played.scratchAuto,
                        overtaken_at: overtake.overtakenAt,
                    },
                ]
            })
            .toSorted((left, right) => right.overtaken_at - left.overtaken_at)
            .slice(0, OVERTAKE_LIMIT)
    },
})

export type RivalOvertakeService = ReturnType<typeof createRivalOvertakeService>
