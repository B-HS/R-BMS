import { afterAll, afterEach, describe, expect, test } from 'bun:test'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { GlobalRegistrator } from '@happy-dom/global-registrator'

GlobalRegistrator.register({ url: 'http://localhost:3000/' })

afterAll(() => GlobalRegistrator.unregister())

const { cleanup, fireEvent, render, within } = await import('@testing-library/react')
const { withLocale } = await import('../support/browse-intl')
const { PlayerRatingPanel } = await import('../../src/widgets/player/player-rating-panel')
const { QUERY_KEY } = await import('../../src/shared/constants/query-key')

type PlayerRating = import('../../src/entities/player.type').PlayerRating

const PLAYER_ID = 'alice'
const BEST = { clear: 'Hard', assist_grade: 0, ex_score: 1600, total_notes: 900, minbp: 12, scratch_auto: false } as const

const RATING: PlayerRating = {
    total: 27.44,
    normal_total: 16.5,
    average: 13.72,
    counted_charts: 2,
    rated_charts: 2,
    chart_limit: 30,
    entries: [
        {
            md5: 'a'.repeat(32),
            title: 'Counted one',
            artist: 'A',
            level: '★12',
            points: { level: 12, score: 2, lamp: 1, total: 15 },
            best: BEST,
        },
        {
            md5: 'b'.repeat(32),
            title: 'Counted two',
            artist: 'B',
            level: 'sl8',
            points: { level: 13.5, score: -1.06, lamp: 0, total: 12.44 },
            best: { ...BEST, clear: 'Easy', scratch_auto: true },
        },
    ],
    candidates: [
        { md5: 'c'.repeat(32), title: 'Never played', artist: 'C', level: '★13', step: { kind: 'lamp', lamp: 'Easy' }, gain: 12, best: null },
        { md5: 'a'.repeat(32), title: 'Counted one', artist: 'A', level: '★12', step: { kind: 'rank', rank: 'AAA' }, gain: 0.5, best: BEST },
    ],
}

const renderPanel = (rating: PlayerRating) => {
    const queryClient = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
    queryClient.setQueryData(QUERY_KEY.PLAYER.RATING(PLAYER_ID), rating)
    return render(<QueryClientProvider client={queryClient}>{withLocale(<PlayerRatingPanel playerId={PLAYER_ID} />)}</QueryClientProvider>)
}

afterEach(() => cleanup())

describe('실력 수치 패널', () => {
    test('합계와 평균을 보이고, 곡마다 레벨·점수·램프 몫을 나눠 적는다', () => {
        const view = renderPanel(RATING)
        expect(view.getByText('27.44')).toBeTruthy()
        expect(view.getByText('★13.72')).toBeTruthy()
        const [first, second] = within(view.getByRole('list')).getAllByRole('listitem')
        expect(first.textContent).toContain('15.00')
        expect(first.textContent).toContain('+2.00')
        expect(second.textContent).toContain('-1.06')
        expect(within(first).getByRole('link', { name: 'Counted one' }).getAttribute('href')).toBe(`/charts/${'a'.repeat(32)}`)
    })

    test('올리기 좋은 곡으로 바꾸면 할 일과 오를 만큼을 보인다', () => {
        const view = renderPanel(RATING)
        fireEvent.click(view.getByRole('radio', { name: '올리기 좋은 곡' }))
        const [first, second] = within(view.getByRole('list')).getAllByRole('listitem')
        expect(first.textContent).toContain('+12.00')
        expect(first.textContent).toContain('EASY')
        expect(second.textContent).toContain('AAA')
    })

    test('합산할 곡이 없으면 표 대신 이유를 보인다', () => {
        const view = renderPanel({
            ...RATING,
            total: 0,
            average: 0,
            normal_total: 0,
            counted_charts: 0,
            rated_charts: 0,
            entries: [],
            candidates: [],
        })
        expect(view.queryByRole('list')).toBeNull()
        expect(view.container.textContent).toContain('난이도표')
    })
})
