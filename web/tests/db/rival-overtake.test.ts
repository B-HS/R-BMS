import { afterAll, beforeAll, describe, expect, test } from 'bun:test'
import { inArray } from 'drizzle-orm'
import { compose } from '@server/compose'
import { getDb } from '@server/db'
import { user } from '@server/db/auth-schema'
import { chart, chartBest, rival, score } from '@server/db/schema'
import { scoreSubmissionSchema } from '@server/dto/score'

const hasDatabase = Boolean(process.env.RBMS_DB_E2E)
if (!hasDatabase) {
    console.log('[skip] 라이벌이 넘긴 곡 DB 통합 테스트 건너뜀 — 마이그레이션을 마친 임시 MySQL 을 DATABASE_URL 로 주고 RBMS_DB_E2E=1 로 실행')
}

const PLAYERS = ['overtake_me', 'overtake_friend', 'overtake_stranger'] as const
const CHARTS = ['1', '2', '3'].map((digit) => ({ md5: `0f${digit}`.padEnd(32, digit), sha256: `0f${digit}`.padEnd(64, digit) }))
const [TAKEN, KEPT, ALWAYS_BEHIND] = CHARTS
const HOUR_MS = 3_600_000

type PlayerLogin = (typeof PLAYERS)[number]

const userId = (login: PlayerLogin) => `u_${login}`

const judge = { pgreat: 0, great: 0, good: 0, bad: 0, poor: 0, miss: 0, fast: 0, slow: 0, combobreak: 0 }

describe.skipIf(!hasDatabase)('라이벌이 넘긴 곡 (임시 MySQL)', () => {
    const now = Date.now()

    const submit = (login: PlayerLogin, target: (typeof CHARTS)[number], exScore: number, hoursAgo: number, clear = 'Normal') =>
        compose().scoreService.submit({
            input: scoreSubmissionSchema.parse({
                chart: target,
                player: { id: login },
                mode: 'BEAT_7K',
                clear,
                ex_score: exScore,
                minbp: 10,
                judge,
                total_notes: 1000,
                options: {
                    gauge: 'Normal',
                    random: 'Off',
                    scratch_auto: false,
                    lntype: 0,
                    input_device: 'keyboard',
                    assist: [],
                    judge_rate: 100,
                },
                played_at: now - hoursAgo * HOUR_MS,
            }),
            chartSha256: target.sha256,
            chartMd5: target.md5,
            user: { id: userId(login), loginId: login, name: login },
            buildTrust: 'trusted',
            requireTrustedBuild: false,
            ip: null,
            userAgent: null,
        })

    const takenFrom = async (login: PlayerLogin) =>
        (await compose().rivalOvertakeService.listByUserId({ userId: userId(login), now })).map((row) => [
            row.player.id,
            row.chart.sha256,
            row.ex_score - row.your_ex_score,
        ])

    const removeAll = async () => {
        const db = getDb()
        const ids = PLAYERS.map(userId)
        await db.delete(score).where(inArray(score.userId, ids))
        await db.delete(chartBest).where(inArray(chartBest.userId, ids))
        await db.delete(rival).where(inArray(rival.userId, ids))
        await db.delete(user).where(inArray(user.id, ids))
    }

    afterAll(removeAll)

    beforeAll(async () => {
        const db = getDb()
        await removeAll()
        await db.insert(user).values(PLAYERS.map((login) => ({ id: userId(login), name: login, email: `${login}@overtake.invalid`, loginId: login })))
        await db.insert(rival).values({ userId: userId('overtake_me'), rivalId: userId('overtake_friend') })
        await db
            .insert(chart)
            .values(CHARTS.map((target) => ({ ...target, title: `Overtake ${target.md5.slice(0, 3)}`, mode: 'BEAT_7K', notes: 1000 })))
            .onDuplicateKeyUpdate({ set: { mode: 'BEAT_7K' } })

        await submit('overtake_me', TAKEN, 1500, 10)
        await submit('overtake_friend', TAKEN, 1400, 9, 'ExHard')
        await submit('overtake_friend', TAKEN, 1512, 5)
        await submit('overtake_stranger', TAKEN, 1900, 4)
        await submit('overtake_me', KEPT, 1500, 10)
        await submit('overtake_friend', KEPT, 1500, 5)
        await submit('overtake_friend', ALWAYS_BEHIND, 1600, 10)
        await submit('overtake_me', ALWAYS_BEHIND, 1500, 5)
    })

    test('라이벌로 등록한 사람이 나중에 넘긴 곡만 나온다', async () => {
        expect(await takenFrom('overtake_me')).toEqual([['overtake_friend', TAKEN.sha256, 12]])
        expect(await takenFrom('overtake_friend')).toEqual([])
    })

    test('다시 넘기면 사라진다', async () => {
        await submit('overtake_me', TAKEN, 1600, 1)
        expect(await takenFrom('overtake_me')).toEqual([])
    })
})
