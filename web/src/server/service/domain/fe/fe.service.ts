import { MIN_CLEAR_LAMP_ID, clearLampFromId, type AssistGrade } from '@server/dto/common'
import { fillBlankText, toChartMeta, type ChartRow, type TableTextLookup } from '@server/service/domain/chart/chart.service'
import { playDaysWindowOf, summarisePlayDays } from '@server/service/domain/fe/player-play-days'
import { NO_RANK_POINTS, toPlayerProfile, type PlayerRankPoints, type PlayerRow } from '@server/service/domain/player/player.service'
import type { DisplayedDan } from '@server/dto/dan'
import type { ChartSearchQuery, PlayerLeaderboardQuery } from '@server/dto/fe'

export type ActivityRow = {
    scoreId: string
    loginId: string | null
    playerName: string | null
    clear: number
    assistGrade: AssistGrade
    exScore: number
    minbp: number
    maxCombo: number
    playedAt: number
    scratchAuto: boolean
    chartSha256: string
    chartMd5: string | null
    title: string
    artist: string
    level: number | null
}

export type LampCountRow = {
    clear: number
    assistGrade: AssistGrade
    scratchAuto: boolean
    count: number
}

export type LeaderboardRow = PlayerRow & { plays: number; clearedCharts: number; playedCharts: number }

export type TokenRow = {
    id: string
    label: string
    createdAt: number
    lastUsedAt: number | null
}

export type FeServiceDb = {
    searchCharts: (query: ChartSearchQuery, options: { extraMd5s: string[] }) => Promise<{ rows: ChartRow[]; total: number }>
    listRecentActivity: (limit: number) => Promise<ActivityRow[]>
    listPlayerRecent: (params: { userId: string; page: number; limit: number }) => Promise<{ rows: ActivityRow[]; total: number }>
    /** `ratedUserIds` are the players that have a rating, highest first: the order of the `rating` sort. */
    listPlayerLeaderboard: (query: PlayerLeaderboardQuery, options: { ratedUserIds: string[] }) => Promise<{ rows: LeaderboardRow[]; total: number }>
    countLampsByUser: (userId: string) => Promise<LampCountRow[]>
    listPlayerPlayedAts: (params: { userId: string; from: number; to: number }) => Promise<{ playedAts: number[]; previousPlayedAt: number | null }>
    summarise: () => Promise<{ charts: number; players: number; scores: number }>
    listTokens: (userId: string) => Promise<TokenRow[]>
    deleteToken: (params: { userId: string; tokenId: string }) => Promise<boolean>
}

const buildActivityItem = (row: ActivityRow) => ({
    score_id: row.scoreId,
    player: { id: row.loginId ?? '' },
    player_name: row.playerName ?? '',
    clear: clearLampFromId(row.clear),
    assist_grade: row.assistGrade,
    ex_score: row.exScore,
    minbp: row.minbp,
    max_combo: row.maxCombo,
    played_at: row.playedAt,
    scratch_auto: row.scratchAuto,
    chart: { md5: row.chartMd5 ?? '', sha256: row.chartSha256, title: row.title, artist: row.artist, level: row.level },
})

export const toActivityItem = (row: ActivityRow, lookupTableText?: TableTextLookup) => {
    const text = fillBlankText({ md5: row.chartMd5 ?? '', title: row.title, artist: row.artist }, lookupTableText)
    return buildActivityItem({ ...row, title: text.title, artist: text.artist })
}

export const toLampDistribution = (rows: LampCountRow[]) => {
    const counts = new Map<string, Omit<LampCountRow, 'scratchAuto'>>()
    for (const row of rows) {
        const key = `${row.clear}:${row.assistGrade}`
        counts.set(key, { clear: row.clear, assistGrade: row.assistGrade, count: (counts.get(key)?.count ?? 0) + row.count })
    }
    return [...counts.values()].map((entry) => ({ clear: clearLampFromId(entry.clear), assist_grade: entry.assistGrade, count: entry.count }))
}

export const toLeaderboardItem = (row: LeaderboardRow, dans: DisplayedDan[], points: PlayerRankPoints, includeScratchAuto: boolean) => ({
    ...toPlayerProfile(row, row.plays, points),
    dans,
    cleared_charts: row.clearedCharts,
    played_charts: row.playedCharts,
    rating: includeScratchAuto ? points.total : points.normal,
})

export type FeServiceDeps = {
    db: FeServiceDb
    listDisplayedDans: (userIds: string[]) => Promise<Map<string, DisplayedDan[]>>
    /** The rating of every player that has one. */
    listRankPoints: () => Promise<Map<string, PlayerRankPoints>>
    lookupTableText?: TableTextLookup
    searchTableMd5s?: (query: string) => string[]
}

const orderRatedUserIds = (points: ReadonlyMap<string, PlayerRankPoints>, includeScratchAuto: boolean) =>
    [...points]
        .map(([userId, { total, normal }]) => ({ userId, rating: includeScratchAuto ? total : normal }))
        .filter(({ rating }) => rating > 0)
        .toSorted((left, right) => right.rating - left.rating)
        .map(({ userId }) => userId)

export const createFeService = (deps: FeServiceDeps) => ({
    searchCharts: async (query: ChartSearchQuery) => {
        const extraMd5s = query.q && deps.searchTableMd5s ? deps.searchTableMd5s(query.q) : []
        const { rows, total } = await deps.db.searchCharts(query, { extraMd5s })
        return { items: rows.map((row) => fillBlankText(toChartMeta(row), deps.lookupTableText)), total }
    },

    recentActivity: async (limit: number) => (await deps.db.listRecentActivity(limit)).map((row) => toActivityItem(row, deps.lookupTableText)),

    playerRecent: async (params: { userId: string; page: number; limit: number }) => {
        const { rows, total } = await deps.db.listPlayerRecent(params)
        return { items: rows.map((row) => toActivityItem(row, deps.lookupTableText)), total }
    },

    playerLeaderboard: async (query: PlayerLeaderboardQuery) => {
        const points = await deps.listRankPoints()
        const { rows, total } = await deps.db.listPlayerLeaderboard(query, { ratedUserIds: orderRatedUserIds(points, query.include_scratch_auto) })
        const dansOf = await deps.listDisplayedDans(rows.map((row) => row.id))
        return {
            items: rows.map((row) =>
                toLeaderboardItem(row, dansOf.get(row.id) ?? [], points.get(row.id) ?? NO_RANK_POINTS, query.include_scratch_auto),
            ),
            total,
        }
    },

    playerStats: async (params: { userId: string; totalPlays: number }) => {
        const lamps = await deps.db.countLampsByUser(params.userId)
        return {
            total_plays: params.totalPlays,
            cleared: lamps.filter((row) => row.clear >= MIN_CLEAR_LAMP_ID).reduce((sum, row) => sum + row.count, 0),
            lamps: toLampDistribution(lamps),
            scratch_auto_charts: lamps.filter((row) => row.scratchAuto).reduce((sum, row) => sum + row.count, 0),
        }
    },

    playerPlayDays: async (params: { userId: string; todayStart: number }) => {
        const { from, to } = playDaysWindowOf(params.todayStart)
        const { playedAts, previousPlayedAt } = await deps.db.listPlayerPlayedAts({ userId: params.userId, from, to })
        return summarisePlayDays({ playedAts, previousPlayedAt, todayStart: params.todayStart })
    },

    summary: async () => {
        const summary = await deps.db.summarise()
        return { charts: summary.charts, players: summary.players, scores: summary.scores }
    },

    listTokens: async (userId: string) =>
        (await deps.db.listTokens(userId)).map((row) => ({
            id: row.id,
            label: row.label,
            created_at: row.createdAt,
            last_used_at: row.lastUsedAt,
        })),

    deleteToken: async (params: { userId: string; tokenId: string }) => deps.db.deleteToken(params),
})

export type FeService = ReturnType<typeof createFeService>
