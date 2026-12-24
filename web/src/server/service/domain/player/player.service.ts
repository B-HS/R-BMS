import type { PlayerProfileOutput } from '@server/dto/auth'
import type { DisplayedDan } from '@server/dto/dan'

export type PlayerRow = {
    id: string
    loginId: string
    name: string
    rank: string
    totalPlays: number
    role: string
}

export type PlayerServiceDb = {
    findByLoginId: (loginId: string) => Promise<PlayerRow | null>
    findById: (id: string) => Promise<PlayerRow | null>
    countScores: (userId: string) => Promise<number>
}

/** A player's rating with SCRATCH AUTO runs counted, which is what `rank_points` answers, and without them. */
export type PlayerRankPoints = { total: number; normal: number }

export const NO_RANK_POINTS: PlayerRankPoints = { total: 0, normal: 0 }

export type RankPointsLookup = (userIds: string[]) => Promise<Map<string, PlayerRankPoints>>

export const toPlayerProfile = (row: PlayerRow, totalPlays: number, points: PlayerRankPoints): PlayerProfileOutput => ({
    id: row.loginId,
    name: row.name,
    total_plays: totalPlays,
    rank_points: points.total,
    extra: { rank: row.rank, normal_rank_points: points.normal },
})

export type PlayerServiceDeps = {
    db: PlayerServiceDb
    listDisplayedDans: (userId: string) => Promise<DisplayedDan[]>
    rankPointsOf: RankPointsLookup
}

export const createPlayerService = (deps: PlayerServiceDeps) => {
    const toProfileWithDans = async (row: PlayerRow): Promise<PlayerProfileOutput> => {
        const [totalPlays, dans, points] = await Promise.all([
            deps.db.countScores(row.id),
            deps.listDisplayedDans(row.id),
            deps.rankPointsOf([row.id]),
        ])
        const profile = toPlayerProfile(row, totalPlays, points.get(row.id) ?? NO_RANK_POINTS)
        return { ...profile, extra: { ...profile.extra, dans } }
    }

    return {
        getProfileByLoginId: async (loginId: string) => {
            const row = await deps.db.findByLoginId(loginId)
            return row ? toProfileWithDans(row) : null
        },
        getProfileById: async (id: string) => {
            const row = await deps.db.findById(id)
            return row ? toProfileWithDans(row) : null
        },
    }
}

export type PlayerService = ReturnType<typeof createPlayerService>
