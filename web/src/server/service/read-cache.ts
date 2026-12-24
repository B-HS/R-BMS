import 'server-only'
import { cacheLife, cacheTag, revalidateTag } from 'next/cache'
import { compose, type Composed } from '@server/compose'
import { toScoreRecord } from '@server/service/domain/score/score.service'
import { TABLE_REFRESH_OUTCOME } from '@server/service/domain/table-refresh/table-refresh.validate'
import type { TableRefreshReport } from '@server/service/domain/table-refresh/table-refresh.service'

export const CACHE_TAG = {
    chart: (hash: string) => `chart:${hash}`,
    chartRanking: (sha256: string) => `chart-ranking:${sha256}`,
    chartBest: (sha256: string) => `chart-best:${sha256}`,
    chartSearch: () => 'chart-search',
    score: (scoreId: string) => `score:${scoreId}`,
    player: (loginId: string) => `player:${loginId}`,
    playerProfiles: () => 'player-profiles',
    playerScores: (loginId: string) => `player-scores:${loginId}`,
    playerRecent: (loginId: string) => `player-recent:${loginId}`,
    playerStats: (loginId: string) => `player-stats:${loginId}`,
    playerPlayDays: (loginId: string) => `player-play-days:${loginId}`,
    playerDashboard: (loginId: string) => `player-dashboard:${loginId}`,
    activityRecent: () => 'activity-recent',
    statsSummary: () => 'stats-summary',
    leaderboardPlayers: () => 'leaderboard-players',
    clientBuilds: () => 'client-builds',
}

export const resolveChartSha256Cached = async (hash: string) => {
    'use cache'
    cacheLife('days')
    cacheTag(CACHE_TAG.chart(hash))
    const row = await compose().chartService.findByHash(hash)
    return row ? { sha256: row.sha256, md5: row.md5 } : null
}

export const getChartMetaCached = async (hash: string) => {
    'use cache'
    cacheLife('days')
    cacheTag(CACHE_TAG.chart(hash))
    return compose().chartService.getMetaByHash(hash)
}

export const getChartRankingCached = async (params: Parameters<Composed['scoreService']['getRanking']>[0]) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.chartRanking(params.chartSha256))
    return compose().scoreService.getRanking(params)
}

export const getChartBestCached = async (params: Parameters<Composed['scoreService']['getBest']>[0]) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.chartBest(params.chartSha256))
    return compose().scoreService.getBest(params)
}

export const getScoreCached = async (scoreId: string) => {
    'use cache'
    cacheLife('max')
    cacheTag(CACHE_TAG.score(scoreId))
    return compose().scoreService.getById(scoreId)
}

export const getPlayerProfileCached = async (loginId: string) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.player(loginId), CACHE_TAG.playerProfiles())
    return compose().playerService.getProfileByLoginId(loginId)
}

export const CACHE_PROFILE = {
    chart: 'days',
    ranking: 'minutes',
    player: 'minutes',
    feed: 'minutes',
} as const

export const revalidateOnScoreSubmit = (
    params: { sha256: string; md5: string | null; loginId: string | null },
    revalidate: typeof revalidateTag = revalidateTag,
) => {
    revalidate(CACHE_TAG.chart(params.sha256), CACHE_PROFILE.chart)
    if (params.md5) revalidate(CACHE_TAG.chart(params.md5), CACHE_PROFILE.chart)
    revalidate(CACHE_TAG.chartRanking(params.sha256), CACHE_PROFILE.ranking)
    revalidate(CACHE_TAG.chartBest(params.sha256), CACHE_PROFILE.ranking)
    revalidate(CACHE_TAG.activityRecent(), CACHE_PROFILE.feed)
    revalidate(CACHE_TAG.statsSummary(), CACHE_PROFILE.feed)
    revalidate(CACHE_TAG.leaderboardPlayers(), CACHE_PROFILE.feed)
    if (!params.loginId) return
    revalidate(CACHE_TAG.player(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerScores(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerRecent(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerStats(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerPlayDays(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerDashboard(params.loginId), CACHE_PROFILE.player)
}

export const revalidateOnChartUpsert = (params: { sha256: string; md5: string | null }) => {
    revalidateTag(CACHE_TAG.chart(params.sha256), CACHE_PROFILE.chart)
    if (params.md5) revalidateTag(CACHE_TAG.chart(params.md5), CACHE_PROFILE.chart)
    revalidateTag(CACHE_TAG.chartSearch(), CACHE_PROFILE.ranking)
}

export const CACHE_TAG_EXT = {
    chartReplays: (sha256: string) => `chart-replays:${sha256}`,
    replay: (replayId: string) => `replay:${replayId}`,
    course: (courseHash: string) => `course:${courseHash}`,
    courseRanking: (courseHash: string) => `course-ranking:${courseHash}`,
    courseBest: (courseHash: string) => `course-best:${courseHash}`,
    courseCatalog: () => 'course-catalog',
    tables: () => 'tables',
    table: (tableId: string) => `table:${tableId}`,
    playerRivals: (loginId: string) => `player-rivals:${loginId}`,
}

export const getCourseMetaCached = async (courseHash: string) => {
    'use cache'
    cacheLife('days')
    cacheTag(CACHE_TAG_EXT.course(courseHash))
    return compose().courseService.getMeta(courseHash)
}

export const getCourseRankingCached = async (params: Parameters<Composed['courseService']['getRanking']>[0]) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG_EXT.courseRanking(params.courseHash))
    return compose().courseService.getRanking(params)
}

export const getCourseBestCached = async (params: Parameters<Composed['courseService']['getBest']>[0]) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG_EXT.courseBest(params.courseHash))
    return compose().courseService.getBest(params)
}

export const getCourseCatalogCached = async () => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG_EXT.courseCatalog())
    return compose().courseCatalogService.listGroups()
}

export const getCourseCatalogEntryCached = async (courseHash: string) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG_EXT.courseCatalog())
    return compose().courseCatalogService.getEntry(courseHash)
}

export const getChartReplaysCached = async (params: { chartSha256: string; userId?: string; limit: number }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG_EXT.chartReplays(params.chartSha256))
    return compose().replayService.listByChart(params)
}

export const getReplayCached = async (replayId: string) => {
    'use cache'
    cacheLife('max')
    cacheTag(CACHE_TAG_EXT.replay(replayId))
    return compose().replayService.getById(replayId)
}

export const getTablesCached = async () => {
    'use cache'
    cacheLife('hours')
    cacheTag(CACHE_TAG_EXT.tables())
    return compose().tableService.list()
}

export const getTableCached = async (tableId: string) => {
    'use cache'
    cacheLife('hours')
    cacheTag(CACHE_TAG_EXT.table(tableId))
    return compose().tableService.getById(tableId)
}

export const getRivalsCached = async (loginId: string) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG_EXT.playerRivals(loginId))
    return compose().rivalService.listByLoginId(loginId)
}

export const getClientBuildsCached = async () => {
    'use cache'
    cacheLife('hours')
    cacheTag(CACHE_TAG.clientBuilds())
    return compose().buildService.list()
}

export const searchChartsCached = async (query: Parameters<Composed['feService']['searchCharts']>[0]) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.chartSearch())
    return compose().feService.searchCharts(query)
}

export const getRecentActivityCached = async (limit: number) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.activityRecent())
    return compose().feService.recentActivity(limit)
}

export const getPlayerLeaderboardCached = async (query: Parameters<Composed['feService']['playerLeaderboard']>[0]) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.leaderboardPlayers())
    return compose().feService.playerLeaderboard(query)
}

export const getStatsSummaryCached = async () => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.statsSummary())
    return compose().feService.summary()
}

export const revalidateOnReplayUpload = (
    params: { chartSha256: string; loginId: string | null; scoreId?: string | null },
    revalidate: typeof revalidateTag = revalidateTag,
) => {
    revalidate(CACHE_TAG_EXT.chartReplays(params.chartSha256), CACHE_PROFILE.ranking)
    revalidate(CACHE_TAG.chartRanking(params.chartSha256), CACHE_PROFILE.ranking)
    if (params.scoreId) revalidate(CACHE_TAG.score(params.scoreId), CACHE_PROFILE.ranking)
    if (!params.loginId) return
    revalidate(CACHE_TAG.playerRecent(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerDashboard(params.loginId), CACHE_PROFILE.player)
}

export const revalidateOnCourseSubmit = (
    params: { courseHash: string; loginId: string | null },
    revalidate: typeof revalidateTag = revalidateTag,
) => {
    revalidate(CACHE_TAG_EXT.courseRanking(params.courseHash), CACHE_PROFILE.ranking)
    revalidate(CACHE_TAG_EXT.courseBest(params.courseHash), CACHE_PROFILE.ranking)
    if (!params.loginId) return
    revalidate(CACHE_TAG.playerStats(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.playerDashboard(params.loginId), CACHE_PROFILE.player)
}

export const revalidateOnDanAward = (params: { loginId: string }, revalidate: typeof revalidateTag = revalidateTag) => {
    revalidate(CACHE_TAG.player(params.loginId), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.leaderboardPlayers(), CACHE_PROFILE.feed)
    revalidate(CACHE_TAG.playerDashboard(params.loginId), CACHE_PROFILE.player)
}

const isCatalogChangedBy = (report: TableRefreshReport) =>
    report.outcome === TABLE_REFRESH_OUTCOME.SAVED ||
    (report.courses !== null && report.courses.inserted + report.courses.changed + report.courses.deactivated > 0)

/**
 * Drops the cached reads a table refresh can have made stale: the course catalog when a table was saved or its courses were registered,
 * the course pages of the courses that became dan courses, and every cached profile and the player ranking when dans were awarded.
 */
export const revalidateOnTableRefresh = (reports: readonly TableRefreshReport[], revalidate: typeof revalidateTag = revalidateTag) => {
    if (reports.some(isCatalogChangedBy)) revalidate(CACHE_TAG_EXT.courseCatalog(), CACHE_PROFILE.ranking)
    for (const courseHash of reports.flatMap((report) => report.courses?.newDanHashes ?? [])) {
        revalidate(CACHE_TAG_EXT.course(courseHash), CACHE_PROFILE.chart)
    }
    if (!reports.some((report) => (report.awarded ?? 0) > 0)) return
    revalidate(CACHE_TAG.playerProfiles(), CACHE_PROFILE.player)
    revalidate(CACHE_TAG.leaderboardPlayers(), CACHE_PROFILE.feed)
}

export const revalidateOnCourseUpsert = (courseHash: string) => {
    revalidateTag(CACHE_TAG_EXT.course(courseHash), CACHE_PROFILE.chart)
    revalidateTag(CACHE_TAG_EXT.tables(), CACHE_PROFILE.chart)
}

export const revalidateOnTableUpsert = (tableId: string) => {
    revalidateTag(CACHE_TAG_EXT.table(tableId), CACHE_PROFILE.chart)
    revalidateTag(CACHE_TAG_EXT.tables(), CACHE_PROFILE.chart)
}

export const revalidateOnRivalChange = (loginId: string) => {
    revalidateTag(CACHE_TAG_EXT.playerRivals(loginId), CACHE_PROFILE.player)
}

export const revalidateOnBuildUpsert = () => {
    revalidateTag(CACHE_TAG.clientBuilds(), CACHE_PROFILE.chart)
}

export const getPlayerScoresCached = async (params: {
    loginId: string
    userId: string
    since?: number
    mode?: string
    limit: number
    page: number
}) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerScores(params.loginId))
    const rows = await compose().listPlayerScoreRows(params)
    return rows.map((row) => toScoreRecord(row, null))
}

export const getPlayerRecentCached = async (params: { loginId: string; userId: string; page: number; limit: number }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerRecent(params.loginId))
    return compose().feService.playerRecent(params)
}

export const getPlayerStatsCached = async (params: { loginId: string; userId: string }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerStats(params.loginId))
    const totalPlays = await compose().countPlayerScores(params.userId)
    return compose().feService.playerStats({ userId: params.userId, totalPlays })
}

export const getPlayerRatingCached = async (params: { loginId: string; userId: string }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerStats(params.loginId))
    return compose().ratingService.getByUserId(params.userId)
}

export const getPlayerPlayDaysCached = async (params: { loginId: string; userId: string; todayStart: number }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerPlayDays(params.loginId))
    return compose().feService.playerPlayDays({ userId: params.userId, todayStart: params.todayStart })
}

export const getLeaderboardPositionsCached = async () => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.leaderboardPlayers())
    return compose().dashboardService.leaderboardStandings()
}

export const getDashboardOverviewCached = async (params: { loginId: string; userId: string; todayStart: number }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerDashboard(params.loginId))
    return compose().dashboardService.overview({ userId: params.userId, todayStart: params.todayStart })
}

export const getDashboardCalendarCached = async (params: { loginId: string; userId: string; todayStart: number; days: number }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerDashboard(params.loginId))
    return compose().dashboardService.calendar({ userId: params.userId, todayStart: params.todayStart, days: params.days })
}

export const getDashboardTableProgressCached = async (params: { loginId: string; userId: string; tableId: string }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerDashboard(params.loginId))
    return compose().dashboardService.tableProgress({ userId: params.userId, tableId: params.tableId })
}

export const getDashboardCoursesCached = async (params: { loginId: string; userId: string }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerDashboard(params.loginId), CACHE_TAG_EXT.courseCatalog())
    return compose().dashboardService.courses({ userId: params.userId })
}

export const getDashboardReplaysCached = async (params: { loginId: string; userId: string; limit: number }) => {
    'use cache'
    cacheLife('minutes')
    cacheTag(CACHE_TAG.playerDashboard(params.loginId))
    return compose().dashboardService.replays({ userId: params.userId, limit: params.limit })
}
