import { beforeAll, describe, expect, test } from 'bun:test'
import { inArray } from 'drizzle-orm'
import { compose } from '@server/compose'
import { getDb } from '@server/db'
import { user } from '@server/db/auth-schema'
import { chart, chartBest, score } from '@server/db/schema'
import { scoreSubmissionSchema } from '@server/dto/score'
import { RATING_FOLDER_ID } from '@server/service/domain/rating/rating.service'
import { getSnapshotTables } from '@server/service/domain/table-snapshot/table-snapshot.data'

const hasDatabase = Boolean(process.env.RBMS_DB_E2E)
if (!hasDatabase) {
    console.log('[skip] 실력 수치 DB 통합 테스트 건너뜀 — 마이그레이션을 마친 임시 MySQL 을 DATABASE_URL 로 주고 RBMS_DB_E2E=1 로 실행')
}

const NOTES = 900
const AA_EX = (NOTES * 2 * 21) / 27
const AAA_EX = (NOTES * 2 * 24) / 27
const BASE_PLAYED_AT = 1_780_000_000_000
const PLAYERS = ['rating_high', 'rating_low', 'rating_scratch', 'rating_none', 'rating_mixed'] as const

type PlayerLogin = (typeof PLAYERS)[number]

const userId = (login: PlayerLogin) => `u_${login}`

const judge = { pgreat: 0, great: 0, good: 0, bad: 0, poor: 0, miss: 0, fast: 0, slow: 0, combobreak: 0 }

const md5AtLevel = (level: string) => {
    const entry = getSnapshotTables()
        .get('insane1')
        ?.entries.find((candidate) => candidate.level === level)
    if (!entry) throw new Error(`발광 표에 ★${level} 이 없다`)
    return entry.md5
}

const shaOf = (md5: string) => `${md5}${md5}`

describe.skipIf(!hasDatabase)('실력 수치 (임시 MySQL)', () => {
    const submit = (login: PlayerLogin, play: { md5: string; clear: string; exScore: number; scratchAuto?: boolean; offset: number }) =>
        compose().scoreService.submit({
            input: scoreSubmissionSchema.parse({
                chart: { md5: play.md5, sha256: shaOf(play.md5) },
                player: { id: login },
                mode: 'BEAT_7K',
                clear: play.clear,
                ex_score: play.exScore,
                minbp: 10,
                judge,
                total_notes: NOTES,
                options: {
                    gauge: 'Normal',
                    random: 'Off',
                    scratch_auto: play.scratchAuto ?? false,
                    lntype: 0,
                    input_device: 'keyboard',
                    assist: play.scratchAuto ? ['AUTO_SCRATCH'] : [],
                    judge_rate: 100,
                },
                played_at: BASE_PLAYED_AT + play.offset * 1000,
            }),
            chartSha256: shaOf(play.md5),
            chartMd5: play.md5,
            user: { id: userId(login), loginId: login, name: login },
            buildTrust: 'trusted',
            requireTrustedBuild: false,
            ip: null,
            userAgent: null,
        })

    const ratingLeaderboard = async (includeScratchAuto: boolean) =>
        (await compose().feService.playerLeaderboard({ sort: 'rating', page: 1, limit: 100, include_scratch_auto: includeScratchAuto })).items
            .filter((item) => PLAYERS.some((login) => login === item.id))
            .map((item) => [item.id, item.rating] as const)

    beforeAll(async () => {
        const db = getDb()
        const ids = PLAYERS.map(userId)
        const charts = ['12', '13', '5'].map(md5AtLevel)
        await db.delete(score).where(inArray(score.userId, ids))
        await db.delete(chartBest).where(inArray(chartBest.userId, ids))
        await db.delete(user).where(inArray(user.id, ids))
        await db.insert(user).values(PLAYERS.map((login) => ({ id: userId(login), name: login, email: `${login}@rating.invalid`, loginId: login })))
        await db
            .insert(chart)
            .values(charts.map((md5) => ({ sha256: shaOf(md5), md5, title: `R ${md5.slice(0, 4)}`, mode: 'BEAT_7K', notes: NOTES })))
            .onDuplicateKeyUpdate({ set: { mode: 'BEAT_7K' } })

        await submit('rating_high', { md5: md5AtLevel('12'), clear: 'Hard', exScore: AAA_EX, offset: 1 })
        await submit('rating_high', { md5: md5AtLevel('13'), clear: 'Easy', exScore: AA_EX, offset: 2 })
        await submit('rating_low', { md5: md5AtLevel('5'), clear: 'Easy', exScore: AA_EX, offset: 3 })
        await submit('rating_scratch', { md5: md5AtLevel('12'), clear: 'Easy', exScore: AA_EX, scratchAuto: true, offset: 4 })
        await submit('rating_none', { md5: md5AtLevel('12'), clear: 'Failed', exScore: AA_EX, offset: 5 })
    })

    test('제출한 최고 기록에서 바로 계산한다', async () => {
        const points = await compose().ratingService.pointsOf(PLAYERS.map(userId))
        expect(points.get(userId('rating_high'))).toEqual({ total: 28, normal: 28 })
        expect(points.get(userId('rating_low'))).toEqual({ total: 5, normal: 5 })
        expect(points.get(userId('rating_scratch'))).toEqual({ total: 11, normal: 0 })
        expect(points.get(userId('rating_none'))).toEqual({ total: 0, normal: 0 })
    })

    test('램프와 점수를 서로 다른 판에서 내도 각각의 최고를 쓴다', async () => {
        const pointsOf = async () => (await compose().ratingService.pointsOf([userId('rating_mixed')])).get(userId('rating_mixed'))?.total
        const md5 = md5AtLevel('12')
        await submit('rating_mixed', { md5, clear: 'Hard', exScore: AA_EX, offset: 10 })
        expect(await pointsOf()).toBe(13)
        await submit('rating_mixed', { md5, clear: 'Easy', exScore: AAA_EX, offset: 11 })
        expect(await pointsOf()).toBe(15)
        await submit('rating_mixed', { md5, clear: 'ExHard', exScore: AA_EX, offset: 12 })
        expect(await pointsOf()).toBe(16)
    })

    test('순위의 실력 정렬은 SCRATCH AUTO 를 넣고 뺀 값을 따로 쓴다', async () => {
        expect((await ratingLeaderboard(true)).slice(0, 4)).toEqual([
            ['rating_high', 28],
            ['rating_mixed', 16],
            ['rating_scratch', 11],
            ['rating_low', 5],
        ])
        expect((await ratingLeaderboard(false)).slice(0, 3)).toEqual([
            ['rating_high', 28],
            ['rating_mixed', 16],
            ['rating_low', 5],
        ])
    })

    test('게임이 받는 폴더에 합산한 곡이 점수 순으로 들어간다', async () => {
        const folder = await compose().ratingService.getFolder({ userId: userId('rating_high'), folderId: RATING_FOLDER_ID.COUNTED })
        expect(folder?.items.map((item) => item.md5)).toEqual([md5AtLevel('12'), md5AtLevel('13')])
    })
})
