import { describe, expect, test } from 'bun:test'
import { clearLampToId, type AssistGrade, type ClearLamp } from '@server/dto/common'
import {
    indexRatedCharts,
    listCandidates,
    pickRatedBests,
    ratePlay,
    ratePlayer,
    type RatedChart,
    type RatingBest,
} from '@server/service/domain/rating/rating'
import { RATED_TABLE_LEVELS, RATING_CHART_LIMIT } from '@server/service/domain/rating/rating.constants'
import { createRatingService, RATING_FOLDER_ID } from '@server/service/domain/rating/rating.service'
import { getSnapshotTables, type SnapshotTable } from '@server/service/domain/table-snapshot/table-snapshot.data'

const NOTES = 1000
const MAX_EX = NOTES * 2
const FULL_STEPS = 27

const md5Of = (seed: number) => seed.toString(16).padStart(32, '0')

const exAt = (step: number) => Math.round((MAX_EX * step) / FULL_STEPS)

const best = (
    md5: string,
    lamp: ClearLamp,
    exScore: number,
    extra: Partial<Pick<RatingBest, 'minbp' | 'scratchAuto'>> & { grade?: AssistGrade } = {},
): RatingBest => ({
    md5,
    clear: clearLampToId(lamp),
    assistGrade: extra.grade ?? 0,
    exScore,
    totalNotes: NOTES,
    minbp: extra.minbp ?? 0,
    scratchAuto: extra.scratchAuto ?? false,
    updatedAt: 100,
})

const chart = (seed: number, value: number): RatedChart => ({ md5: md5Of(seed), title: `T${seed}`, artist: 'A', label: `★${value}`, value })

const chartsOf = (charts: RatedChart[]) => new Map(charts.map((entry) => [entry.md5, entry]))

const tableOf = (id: string, symbol: string, entries: [seed: number, level: string][]) => ({
    id,
    header: { symbol },
    entries: entries.map(([seed, level]) => ({
        md5: md5Of(seed),
        level,
        title: `T${seed}`,
        artist: 'A',
        url: '',
        url_diff: '',
        name_diff: '',
        comment: '',
        lr2_bmsid: '',
    })),
})

describe('곡 점수: 레벨 + 점수 보정 + 램프 보정', () => {
    const cases: [name: string, level: number, lamp: ClearLamp, step: number, total: number][] = [
        ['★12 를 AA 로 EASY 클리어하면 레벨 그대로', 12, 'Easy', 21, 12],
        ['★12 를 AAA 로 HARD 클리어', 12, 'Hard', 24, 15],
        ['★12 를 A 로 CLEAR', 12, 'Normal', 18, 11.5],
        ['★12 를 AAA 로 풀콤보', 12, 'FullCombo', 24, 17],
        ['★20 을 B 로 EASY 클리어', 20, 'Easy', 15, 18],
        ['점수가 아무리 낮아도 보정은 -3 까지', 12, 'Easy', 3, 9],
        ['이론치', 12, 'Max', 27, 19],
        ['0 아래로는 내려가지 않는다', 1, 'AssistEasy', 12, 0],
    ]
    for (const [name, level, lamp, step, total] of cases) {
        test(name, () => expect(ratePlay(level, best(md5Of(1), lamp, exAt(step)))?.total).toBeCloseTo(total, 1))
    }

    test('클리어하지 못한 판은 점수가 없다', () => {
        expect(ratePlay(12, best(md5Of(1), 'Failed', exAt(24)))).toBeNull()
        expect(ratePlay(12, best(md5Of(1), 'NoPlay', 0))).toBeNull()
    })

    test('SCRATCH AUTO 는 그 게이지의 램프로 읽고 1 을 뺀다', () => {
        const normal = ratePlay(12, best(md5Of(1), 'Hard', exAt(24)))
        const scratchAuto = ratePlay(12, best(md5Of(1), 'LightAssistEasy', exAt(24), { grade: 3, scratchAuto: true }))
        expect(scratchAuto?.total).toBeCloseTo((normal?.total ?? 0) - 1, 5)
    })

    test('점수나 램프가 오르면 곡 점수는 내려가지 않는다', () => {
        const lamps = ['AssistEasy', 'Easy', 'Normal', 'Hard', 'ExHard', 'FullCombo', 'Perfect', 'Max'] as const
        for (let ex = 0; ex < MAX_EX; ex += 25) {
            const totals = lamps.map((lamp) => ratePlay(15, best(md5Of(1), lamp, ex))?.total ?? 0)
            expect(totals).toEqual(totals.toSorted((left, right) => left - right))
            expect(ratePlay(15, best(md5Of(1), 'Easy', ex + 25))?.total ?? 0).toBeGreaterThanOrEqual(totals[1])
        }
    })
})

describe('난이도표', () => {
    test('여러 표에 있는 곡은 가장 높은 값 하나로만 센다', () => {
        const charts = indexRatedCharts([
            tableOf('insane1', '★', [[1, '10']]),
            tableOf('stella-sl', 'sl', [
                [1, '7'],
                [2, '0'],
            ]),
        ])
        expect(charts.get(md5Of(1))).toMatchObject({ value: 12, label: 'sl7' })
        expect(charts.size).toBe(2)
    })

    test('값이 없는 레벨과 모르는 표는 세지 않는다', () => {
        expect(indexRatedCharts([tableOf('insane1', '★', [[1, '???']]), tableOf('blocked', '', [[2, '1']])]).size).toBe(0)
    })

    test('같은 표 안에서는 레벨이 높을수록 값이 크다', () => {
        for (const levels of Object.values(RATED_TABLE_LEVELS)) {
            const values = Object.entries(levels)
                .toSorted(([left], [right]) => Number(left) - Number(right))
                .map(([, value]) => value)
            expect(new Set(values).size).toBe(values.length)
            expect(values).toEqual(values.toSorted((left, right) => left - right))
        }
    })

    test('저장소에 든 발광 표는 ??? 다섯 곡을 뺀 전부가 대상이다', () => {
        const table = getSnapshotTables().get('insane1')
        const unknown = table?.entries.filter((entry) => entry.level === '???').length ?? 0
        expect(indexRatedCharts(getSnapshotTables().values()).size).toBe((table?.entries.length ?? 0) - unknown)
    })
})

describe('합계', () => {
    test('상위 30곡만 더하고, 소수 둘째 자리의 곡 점수를 더한 값과 정확히 같다', () => {
        const charts = Array.from({ length: 40 }, (_, index) => chart(index + 1, 10))
        const rating = ratePlayer(
            chartsOf(charts),
            charts.map((entry, index) => best(entry.md5, 'Easy', exAt(21) + index * 7)),
        )
        expect(rating.entries).toHaveLength(RATING_CHART_LIMIT)
        expect(rating.ratedCharts).toBe(40)
        expect(rating.entries[0].md5).toBe(md5Of(40))
        expect(rating.total).toBeCloseTo(
            rating.entries.reduce((sum, entry) => sum + entry.points.total, 0),
            5,
        )
    })

    test('30곡이 안 되면 있는 만큼만 더하므로 곡을 늘리면 오른다', () => {
        const charts = chartsOf([chart(1, 10), chart(2, 10)])
        const one = ratePlayer(charts, [best(md5Of(1), 'Easy', exAt(21))])
        const two = ratePlayer(charts, [best(md5Of(1), 'Easy', exAt(21)), best(md5Of(2), 'Easy', exAt(21))])
        expect(two.total).toBeGreaterThan(one.total)
        expect(two.average).toBeCloseTo(one.average, 5)
    })

    test('한 곡의 일반 기록과 SCRATCH AUTO 기록은 점수가 높은 쪽만 쓴다', () => {
        const charts = chartsOf([chart(1, 10)])
        const normal = best(md5Of(1), 'Failed', exAt(24))
        const scratchAuto = best(md5Of(1), 'LightAssistEasy', exAt(21), { grade: 1, scratchAuto: true })
        expect(pickRatedBests(charts, [normal, scratchAuto])).toEqual([scratchAuto])
        const cleared = best(md5Of(1), 'Easy', exAt(18))
        const equal = best(md5Of(1), 'LightAssistEasy', exAt(21), { grade: 1, scratchAuto: true })
        expect(pickRatedBests(charts, [equal, cleared])).toEqual([cleared])
    })
})

describe('올리기 좋은 곡', () => {
    const played = Array.from({ length: 30 }, (_, index) => chart(index + 1, 12))
    const bests = played.map((entry) => best(entry.md5, 'Easy', exAt(21), { minbp: 200 }))

    test('기록이 하나도 없으면 비어 있다', () => {
        const charts = chartsOf(played)
        expect(listCandidates(charts, [], ratePlayer(charts, []))).toEqual([])
    })

    test('말한 단계를 밟으면 합계가 말한 만큼 오른다', () => {
        const charts = chartsOf([...played, chart(50, 13)])
        const reachable = [best(md5Of(1), 'Easy', exAt(21), { minbp: 30 }), ...bests.slice(1)]
        const rating = ratePlayer(charts, reachable)
        const candidates = listCandidates(charts, reachable, rating)
        const lampStep = candidates.find((candidate) => candidate.md5 === md5Of(1))
        expect(lampStep).toMatchObject({ step: { kind: 'lamp', lamp: 'Hard' }, gain: 1 })
        const after = ratePlayer(charts, [best(md5Of(1), 'Hard', exAt(21), { minbp: 30 }), ...reachable.slice(1)])
        expect(after.total - rating.total).toBeCloseTo(lampStep?.gain ?? 0, 5)
    })

    test('BP 가 많으면 HARD 를, 점수가 많이 모자라면 다음 등급을 권하지 않는다', () => {
        const charts = chartsOf(played)
        expect(listCandidates(charts, bests, ratePlayer(charts, bests))).toEqual([])
        const near = [best(md5Of(1), 'Easy', exAt(23), { minbp: 200 }), ...bests.slice(1)]
        expect(listCandidates(charts, near, ratePlayer(charts, near))).toMatchObject([{ md5: md5Of(1), step: { kind: 'rank', rank: 'AAA' } }])
    })

    test('내 레벨에서 먼 곡은 나오지 않는다', () => {
        const charts = chartsOf([...played, chart(60, 25), chart(61, 13.5), chart(62, 2)])
        const candidates = listCandidates(charts, bests, ratePlayer(charts, bests))
        expect(candidates.map((candidate) => candidate.md5)).toEqual([md5Of(61)])
        expect(candidates[0]).toMatchObject({ best: null, step: { kind: 'lamp', lamp: 'Easy' }, gain: 0.5 })
    })
})

describe('실력 수치 서비스', () => {
    const table = tableOf('insane1', '★', [
        [1, '10'],
        [2, '10'],
        [3, '10'],
    ])
    const rows = [
        { ...best(md5Of(1), 'Easy', exAt(21)), userId: 'u1' },
        { ...best(md5Of(2), 'LightAssistEasy', exAt(21), { grade: 1, scratchAuto: true }), userId: 'u1' },
        { ...best(md5Of(1), 'Failed', exAt(21)), userId: 'u2' },
        { ...best(md5Of(99), 'Max', MAX_EX), userId: 'u3' },
    ]
    const service = createRatingService({
        loadTables: async () => new Map([[table.id, { ...table, attribution: null } as unknown as SnapshotTable]]),
        db: { listBests: async ({ userIds }) => rows.filter((row) => !userIds || userIds.includes(row.userId)) },
    })

    test('일반 판만의 값과 SCRATCH AUTO 를 넣은 값을 함께 준다', async () => {
        const points = await service.pointsOf(['u1', 'u2'])
        expect(points.get('u1')).toEqual({ total: 19, normal: 10 })
        expect(points.get('u2')).toEqual({ total: 0, normal: 0 })
        expect((await service.listPoints()).size).toBe(3)
        expect((await service.pointsOf([])).size).toBe(0)
    })

    test('게임에 줄 두 폴더: 합산한 곡과 올리기 좋은 곡', async () => {
        const folders = await service.listFolders('u1')
        expect(folders.map((folder) => [folder.id, folder.name])).toEqual([
            [RATING_FOLDER_ID.COUNTED, 'RATING 19.00'],
            [RATING_FOLDER_ID.CANDIDATES, 'RATING UP'],
        ])
        const counted = await service.getFolder({ userId: 'u1', folderId: RATING_FOLDER_ID.COUNTED })
        expect(counted?.items.map((item) => item.md5)).toEqual([md5Of(1), md5Of(2)])
        const candidates = await service.getFolder({ userId: 'u1', folderId: RATING_FOLDER_ID.CANDIDATES })
        expect(candidates?.item_count).toBe(candidates?.items.length)
        expect(candidates?.items.map((item) => item.md5)).toContain(md5Of(3))
    })

    test('표의 곡을 하나도 클리어하지 않았으면 폴더가 없다', async () => {
        expect(await service.listFolders('u2')).toEqual([])
        expect(await service.getFolder({ userId: 'u3', folderId: RATING_FOLDER_ID.COUNTED })).toBeNull()
    })
})
