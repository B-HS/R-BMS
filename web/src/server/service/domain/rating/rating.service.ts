import { clearLampFromId } from '@server/dto/common'
import type { FolderDetailOutput, FolderSummaryOutput } from '@server/dto/folder'
import type { PlayerRatingOutput, RatingBestOutput, RatingCandidateOutput, RatingEntryOutput } from '@server/dto/rating'
import type { PlayerRankPoints } from '@server/service/domain/player/player.service'
import { RATING_CHART_LIMIT, RATING_FORMULA_VERSION, RATING_POINT_DECIMALS } from '@server/service/domain/rating/rating.constants'
import {
    indexRatedCharts,
    listCandidates,
    pickRatedBests,
    ratePlayer,
    type RatedChart,
    type RatingBest,
    type RatingCandidate,
    type RatingEntry,
} from '@server/service/domain/rating/rating'
import type { SnapshotTable } from '@server/service/domain/table-snapshot/table-snapshot.data'

export type RatingServiceDeps = {
    loadTables: () => Promise<ReadonlyMap<string, SnapshotTable>>
    db: {
        /** The best of the given players, or of every player, on every chart they have a ranked play of. */
        listBests: (params: { userIds?: string[] }) => Promise<(RatingBest & { userId: string })[]>
    }
}

/** The ids of the two folders only the game sees. No folder a player makes can have them: those start with `uf_` and 30 hex digits. */
export const RATING_FOLDER_ID = { COUNTED: 'rating_counted', CANDIDATES: 'rating_candidates' } as const

const RATING_FOLDER_IDS: readonly string[] = Object.values(RATING_FOLDER_ID)

export const isRatingFolderId = (folderId: string) => RATING_FOLDER_IDS.includes(folderId)

const toBestOutput = (best: RatingBest): RatingBestOutput => ({
    clear: clearLampFromId(best.clear),
    assist_grade: best.assistGrade,
    ex_score: best.exScore,
    total_notes: best.totalNotes,
    minbp: best.minbp,
    scratch_auto: best.scratchAuto,
})

const toChartOutput = (chart: RatedChart) => ({ md5: chart.md5, title: chart.title, artist: chart.artist, level: chart.label })

const toEntryOutput = (entry: RatingEntry): RatingEntryOutput => ({ ...toChartOutput(entry), best: toBestOutput(entry.best), points: entry.points })

const toCandidateOutput = (candidate: RatingCandidate): RatingCandidateOutput => ({
    ...toChartOutput(candidate),
    best: candidate.best ? toBestOutput(candidate.best) : null,
    step: candidate.step,
    gain: candidate.gain,
})

const isNormal = (best: RatingBest) => !best.scratchAuto

/** When the rating of these bests last could have changed, moved on by the formula's version so a changed formula is a new stamp too. */
const latestStampOf = (tables: ReadonlyMap<string, SnapshotTable>, bests: readonly RatingBest[]) =>
    [...[...tables.values()].map((table) => table.attribution?.fetchedAt ?? 0), ...bests.map((best) => best.updatedAt)].reduce(
        (latest, stamp) => Math.max(latest, stamp),
        0,
    ) + RATING_FORMULA_VERSION

type FolderSource = { id: string; name: string; description: string; items: { md5: string; title: string; artist: string; note: string }[] }

const toFolderDetail = (folder: FolderSource, position: number, updatedAt: number): FolderDetailOutput => ({
    id: folder.id,
    name: folder.name,
    description: folder.description,
    is_public: false,
    position,
    item_count: folder.items.length,
    updated_at: updatedAt,
    items: folder.items.map((item) => ({ ...item, sha256: '' })),
})

const toFolderSummary = (folder: FolderDetailOutput): FolderSummaryOutput => ({
    id: folder.id,
    name: folder.name,
    description: folder.description,
    is_public: folder.is_public,
    position: folder.position,
    item_count: folder.item_count,
    updated_at: folder.updated_at,
})

const formatPoints = (points: number) => points.toFixed(RATING_POINT_DECIMALS)

/**
 * The player rating. It is worked out from the stored bests and the difficulty tables whenever it is asked for and is stored nowhere, so
 * a new score, a refreshed table or a changed formula shows without recomputing anything. The callers cache what they read.
 */
export const createRatingService = (deps: RatingServiceDeps) => {
    const pointsPerPlayer = async (userIds?: string[]) => {
        if (userIds?.length === 0) return new Map<string, PlayerRankPoints>()
        const [tables, bests] = await Promise.all([deps.loadTables(), deps.db.listBests({ userIds })])
        const charts = indexRatedCharts(tables.values())
        const bestsOf = Map.groupBy(bests, (best) => best.userId)
        return new Map(
            [...bestsOf].map(([userId, own]) => [
                userId,
                {
                    total: ratePlayer(charts, pickRatedBests(charts, own)).total,
                    normal: ratePlayer(charts, own.filter(isNormal)).total,
                } satisfies PlayerRankPoints,
            ]),
        )
    }

    const readPlayer = async (userId: string) => {
        const [tables, bests] = await Promise.all([deps.loadTables(), deps.db.listBests({ userIds: [userId] })])
        const charts = indexRatedCharts(tables.values())
        const picked = pickRatedBests(charts, bests)
        const rating = ratePlayer(charts, picked)
        return {
            rating,
            normal: ratePlayer(charts, bests.filter(isNormal)),
            candidates: listCandidates(charts, picked, rating),
            updatedAt: latestStampOf(tables, bests),
        }
    }

    /** The two folders the game shows under MY FOLDERS, or none for a player who has no rated chart yet. */
    const readFolders = async (userId: string): Promise<FolderDetailOutput[]> => {
        const { rating, candidates, updatedAt } = await readPlayer(userId)
        if (rating.entries.length === 0) return []
        const sources: FolderSource[] = [
            {
                id: RATING_FOLDER_ID.COUNTED,
                name: `RATING ${formatPoints(rating.total)}`,
                description: '',
                items: rating.entries.map(({ md5, title, artist, points }) => ({ md5, title, artist, note: formatPoints(points.total) })),
            },
            {
                id: RATING_FOLDER_ID.CANDIDATES,
                name: 'RATING UP',
                description: '',
                items: candidates.map(({ md5, title, artist, gain }) => ({ md5, title, artist, note: `+${formatPoints(gain)}` })),
            },
        ]
        return sources.map((folder, position) => toFolderDetail(folder, position, updatedAt))
    }

    return {
        /** The points of these players; a player with no stored best is not in the answer. */
        pointsOf: async (userIds: string[]) => pointsPerPlayer(userIds),

        /** The points of every player that has a stored best. */
        listPoints: async () => pointsPerPlayer(),

        getByUserId: async (userId: string): Promise<PlayerRatingOutput> => {
            const { rating, normal, candidates } = await readPlayer(userId)
            return {
                total: rating.total,
                normal_total: normal.total,
                average: rating.average,
                counted_charts: rating.entries.length,
                rated_charts: rating.ratedCharts,
                chart_limit: RATING_CHART_LIMIT,
                entries: rating.entries.map(toEntryOutput),
                candidates: candidates.map(toCandidateOutput),
            }
        },

        listFolders: async (userId: string) => (await readFolders(userId)).map(toFolderSummary),

        getFolder: async (params: { userId: string; folderId: string }) =>
            (await readFolders(params.userId)).find((folder) => folder.id === params.folderId) ?? null,
    }
}

export type RatingService = ReturnType<typeof createRatingService>
