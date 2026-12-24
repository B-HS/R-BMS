import { describe, expect, test } from 'bun:test'
import type { DisplayedDan } from '@server/dto/dan'
import { createFeService, type FeServiceDb, type LeaderboardRow } from '@server/service/domain/fe/fe.service'
import { createPlayerService, type PlayerRow } from '@server/service/domain/player/player.service'

const ALICE: PlayerRow = { id: 'u_alice', loginId: 'alice', name: 'Alice', rank: '', totalPlays: 0, role: 'user' }
const BOB: PlayerRow = { id: 'u_bob', loginId: 'bob', name: 'Bob', rank: '', totalPlays: 0, role: 'user' }
const ALICE_PLAYS = 12

const GENOSIDE_SP_DAN: DisplayedDan = { system: 'genoside2018_sp', name: 'GENOSIDE 2018 SP', label: '発狂五段', assisted: false }
const GENOSIDE_SP_ASSISTED_DAN: DisplayedDan = { system: 'genoside2018_sp', name: 'GENOSIDE 2018 SP', label: 'A-発狂六段', assisted: true }
const STELLA_DAN: DisplayedDan = { system: 'stella', name: 'Stella', label: 'st3', assisted: false }

const leaderboardRow = (row: PlayerRow): LeaderboardRow => ({ ...row, plays: 1, clearedCharts: 1, playedCharts: 1 })

const feDb = (rows: LeaderboardRow[]): FeServiceDb => ({
    searchCharts: async () => ({ rows: [], total: 0 }),
    listRecentActivity: async () => [],
    listPlayerRecent: async () => ({ rows: [], total: 0 }),
    listPlayerLeaderboard: async () => ({ rows, total: rows.length }),
    countLampsByUser: async () => [],
    listPlayerPlayedAts: async () => ({ playedAts: [], previousPlayedAt: null }),
    summarise: async () => ({ charts: 0, players: 0, scores: 0 }),
    listTokens: async () => [],
    deleteToken: async () => false,
})

describe('플레이어 프로필의 표시 단위', () => {
    test('플레이어 프로필 extra 에 표시 단위가 들어간다', async () => {
        const asked: string[] = []
        const service = createPlayerService({
            db: { findByLoginId: async () => ALICE, findById: async () => ALICE, countScores: async () => ALICE_PLAYS },
            rankPointsOf: async () => new Map([[ALICE.id, { total: 41.5, normal: 40 }]]),
            listDisplayedDans: async (userId) => {
                asked.push(userId)
                return [GENOSIDE_SP_DAN, GENOSIDE_SP_ASSISTED_DAN, STELLA_DAN]
            },
        })

        const profile = await service.getProfileByLoginId('alice')

        expect(asked).toEqual([ALICE.id])
        expect(profile).toEqual({
            id: 'alice',
            name: 'Alice',
            total_plays: ALICE_PLAYS,
            rank_points: 41.5,
            extra: { rank: '', normal_rank_points: 40, dans: [GENOSIDE_SP_DAN, GENOSIDE_SP_ASSISTED_DAN, STELLA_DAN] },
        })
    })

    test('단위가 없으면 빈 목록이고, 없는 플레이어는 단위를 묻지 않는다', async () => {
        const asked: string[] = []
        const service = createPlayerService({
            db: { findByLoginId: async () => null, findById: async () => ALICE, countScores: async () => 0 },
            rankPointsOf: async () => new Map([[ALICE.id, { total: 41.5, normal: 40 }]]),
            listDisplayedDans: async (userId) => {
                asked.push(userId)
                return []
            },
        })

        expect(await service.getProfileByLoginId('nobody')).toBeNull()
        expect((await service.getProfileById(ALICE.id))?.extra).toEqual({ rank: '', normal_rank_points: 40, dans: [] })
        expect(asked).toEqual([ALICE.id])
    })
})

describe('플레이어 순위의 표시 단위', () => {
    test('순위 행마다 표시 단위가 붙고 조회는 한 번이다', async () => {
        const asked: string[][] = []
        const service = createFeService({
            db: feDb([leaderboardRow(ALICE), leaderboardRow(BOB)]),
            listRankPoints: async () => new Map([[ALICE.id, { total: 41.5, normal: 40 }]]),
            listDisplayedDans: async (userIds) => {
                asked.push(userIds)
                return new Map([[ALICE.id, [STELLA_DAN]]])
            },
        })

        const { items } = await service.playerLeaderboard({ sort: 'cleared', page: 1, limit: 20, include_scratch_auto: false })

        expect(asked).toEqual([[ALICE.id, BOB.id]])
        expect(items.map((item) => [item.id, item.dans])).toEqual([
            ['alice', [STELLA_DAN]],
            ['bob', []],
        ])
    })
})

describe('실력 수치로 정렬한 순위', () => {
    test('정렬에는 높은 순의 플레이어 id 를 넘기고, 행의 수치는 SCRATCH AUTO 포함 여부를 따른다', async () => {
        const orders: string[][] = []
        const service = createFeService({
            db: {
                ...feDb([leaderboardRow(ALICE), leaderboardRow(BOB)]),
                listPlayerLeaderboard: async (_query, { ratedUserIds }) => {
                    orders.push(ratedUserIds)
                    return { rows: [leaderboardRow(BOB), leaderboardRow(ALICE)], total: 2 }
                },
            },
            listDisplayedDans: async () => new Map(),
            listRankPoints: async () =>
                new Map([
                    [ALICE.id, { total: 30, normal: 30 }],
                    [BOB.id, { total: 50, normal: 0 }],
                ]),
        })
        const included = await service.playerLeaderboard({ sort: 'rating', page: 1, limit: 20, include_scratch_auto: true })
        const excluded = await service.playerLeaderboard({ sort: 'rating', page: 1, limit: 20, include_scratch_auto: false })
        expect(orders).toEqual([[BOB.id, ALICE.id], [ALICE.id]])
        expect(included.items.map((item) => item.rating)).toEqual([50, 30])
        expect(excluded.items.map((item) => item.rating)).toEqual([0, 30])
    })
})
