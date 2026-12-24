const HASH_PREVIEW_LENGTH = 8

export const formatCount = (value: number) => new Intl.NumberFormat('ko-KR').format(value)

export const formatHash = (value: string) => (value.length <= HASH_PREVIEW_LENGTH ? value : `${value.slice(0, HASH_PREVIEW_LENGTH)}…`)

export const DISPLAY_TIME_ZONE = 'Asia/Seoul'

const dateTimeFormat = new Intl.DateTimeFormat('ko-KR', {
    timeZone: DISPLAY_TIME_ZONE,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
})

export const formatDateTime = (epochMs: number) => {
    const date = new Date(epochMs)
    if (Number.isNaN(date.getTime())) return '—'
    const parts = Object.fromEntries(dateTimeFormat.formatToParts(date).map((part) => [part.type, part.value]))
    return `${parts.year}-${parts.month}-${parts.day} ${parts.hour}:${parts.minute}`
}

export const formatPercent = (numerator: number, denominator: number) =>
    denominator === 0 ? '0.00%' : `${((numerator / denominator) * 100).toFixed(2)}%`

const RATING_DECIMALS = 2

const ratingFormat = new Intl.NumberFormat('ko-KR', { minimumFractionDigits: RATING_DECIMALS, maximumFractionDigits: RATING_DECIMALS })

export const formatRating = (points: number) => ratingFormat.format(points)

const MINUTE_MS = 60_000
const MINUTES_PER_HOUR = 60
const MINUTE_DIGITS = 2

export const formatHoursMinutes = (ms: number) => {
    const totalMinutes = Math.round(ms / MINUTE_MS)
    return `${Math.floor(totalMinutes / MINUTES_PER_HOUR)}:${String(totalMinutes % MINUTES_PER_HOUR).padStart(MINUTE_DIGITS, '0')}`
}

const EX_SCORE_PER_NOTE = 2

export const getMaxExScore = (totalNotes: number) => totalNotes * EX_SCORE_PER_NOTE

const UNTITLED_CHART_LABEL = '제목 미등록'

/**
 * Falls back to a hash preview so a chart without uploaded metadata never renders as an empty link.
 * Callers that know the language pass `untitledLabel`; without it the Korean label is used.
 */
export const formatChartTitle = (chart: { title: string; sha256: string }, untitledLabel = UNTITLED_CHART_LABEL) =>
    chart.title.trim() || `${untitledLabel} ${formatHash(chart.sha256)}`
