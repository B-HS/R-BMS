import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { rivalOvertakeListOutputSchema } from '@server/dto/rival-overtake'
import type { AuthUser } from '@server/lib/auth-context'
import { createRivalOvertakeRoute } from '@server/route/rival-overtake'
import {
    createRivalOvertakeService,
    findOvertake,
    OVERTAKE_WINDOW_MS,
    type RankedPlay,
    type RivalChart,
} from '@server/service/domain/rival-overtake/rival-overtake.service'

const ME = 'u_me'
const RIVAL = 'u_friend'
const NOW = 1_797_000_000_000
const HOUR_MS = 3_600_000
const SHA = 'a'.repeat(64)
const FIXTURE_PATH = join(import.meta.dirname, '..', '..', '..', 'contract', 'server-responses', 'rival-overtakes.json')

const shared = (overrides: Partial<RivalChart> = {}): RivalChart => ({
    rivalId: RIVAL,
    rivalLoginId: 'friend',
    rivalName: 'Friend',
    chartSha256: SHA,
    chartMd5: 'b'.repeat(32),
    title: 'Chart',
    artist: 'artist',
    scratchAuto: false,
    ...overrides,
})

const play = (userId: string, exScore: number, hoursAgo: number, overrides: Partial<RankedPlay> = {}): RankedPlay => ({
    userId,
    chartSha256: SHA,
    scratchAuto: false,
    exScore,
    playedAt: NOW - hoursAgo * HOUR_MS,
    ...overrides,
})

const serviceOf = (charts: RivalChart[], plays: RankedPlay[]) =>
    createRivalOvertakeService({
        lookupTableText: () => ({ title: 'From the table', artist: 'table artist' }),
        db: { listRecentRivalCharts: async () => charts, listRankedPlays: async () => plays },
    })

const listOf = (charts: RivalChart[], plays: RankedPlay[]) => serviceOf(charts, plays).listByUserId({ userId: ME, now: NOW })

describe('넘긴 때', () => {
    test('내 최고 점수를 처음 넘은 판의 시각이다. 그 뒤에 더 올린 판이 아니다', () => {
        const own = [play(ME, 1500, 10)]
        const rival = [play(RIVAL, 1400, 12), play(RIVAL, 1505, 5), play(RIVAL, 1512, 1)]
        expect(findOvertake(own, rival)).toEqual({ ownExScore: 1500, rivalExScore: 1512, overtakenAt: NOW - 5 * HOUR_MS })
    })

    test('내가 그 점수를 내기 전부터 앞서 있던 라이벌은 넘긴 것이 아니다', () => {
        expect(findOvertake([play(ME, 1500, 2)], [play(RIVAL, 1512, 5)])).toBeNull()
    })

    test('같은 점수는 넘긴 것이 아니고, 판의 기록이 없으면 알 수 없다', () => {
        expect(findOvertake([play(ME, 1500, 5)], [play(RIVAL, 1500, 1)])).toBeNull()
        expect(findOvertake([], [play(RIVAL, 1512, 1)])).toBeNull()
    })
})

describe('넘긴 곡 목록', () => {
    test('SCRATCH AUTO 판은 SCRATCH AUTO 판끼리만 견준다', async () => {
        const plays = [play(ME, 1500, 10), play(RIVAL, 1512, 5, { scratchAuto: true })]
        expect(await listOf([shared()], plays)).toEqual([])
        const both = await listOf([shared({ scratchAuto: true })], [play(ME, 1500, 10, { scratchAuto: true }), plays[1]])
        expect(both).toMatchObject([{ scratch_auto: true, ex_score: 1512, your_ex_score: 1500 }])
    })

    test('최근 것부터 싣고, 30일보다 오래된 것은 싣지 않는다', async () => {
        const [older, newer, gone] = ['c', 'd', 'e'].map((digit) => digit.repeat(64))
        const old = OVERTAKE_WINDOW_MS / HOUR_MS + 1
        const overtakes = await listOf(
            [older, newer, gone].map((chartSha256) => shared({ chartSha256 })),
            [
                ...[older, newer, gone].map((chartSha256) => play(ME, 1500, old + 1, { chartSha256 })),
                play(RIVAL, 1512, 9, { chartSha256: older }),
                play(RIVAL, 1512, 1, { chartSha256: newer }),
                play(RIVAL, 1512, old, { chartSha256: gone }),
            ],
        )
        expect(overtakes.map((row) => row.chart.sha256)).toEqual([newer, older])
    })

    test('차트에 제목이 없으면 난이도표의 제목을 쓴다', async () => {
        const [row] = await listOf([shared({ title: '', artist: '' })], [play(ME, 1500, 5), play(RIVAL, 1512, 1)])
        expect(row.chart).toMatchObject({ title: 'From the table', artist: 'table artist' })
    })
})

describe('GET /api/players/{id}/rival-overtakes', () => {
    const user: AuthUser = { id: ME, loginId: 'me', name: 'Me', role: 'user' }
    const get = (playerId: string, headers: Record<string, string> = {}) =>
        createRivalOvertakeRoute(() => ({
            authService: { resolveSessionUser: async () => null, resolveApiTokenUser: async (plain) => (plain === 'token' ? user : null) },
            rivalOvertakeService: serviceOf([], []),
        }))(new Request(`http://localhost/api/players/${playerId}/rival-overtakes`, { headers }), { params: Promise.resolve({ playerId }) })

    test('본인만 읽는다', async () => {
        expect((await get('me')).status).toBe(401)
        expect((await get('friend', { authorization: 'Bearer token' })).status).toBe(403)
        const answer = await get('me', { authorization: 'Bearer token' })
        expect(answer.headers.get('cache-control')).toBe('private, no-store')
        expect(await answer.json()).toEqual({ overtakes: [] })
    })

    test('계약 파일은 서버가 보내는 모양이다', () => {
        const fixture: unknown = JSON.parse(readFileSync(FIXTURE_PATH, 'utf8'))
        expect(rivalOvertakeListOutputSchema.parse(fixture)).toEqual(fixture as never)
    })
})
