import { MIN_CLEAR_LAMP_ID, clearLampFromId, clearLampToId, type AssistGrade, type ClearLamp } from '@server/dto/common'
import {
    CANDIDATE_LEVEL_RANGE,
    LAMP_OF_ASSIST_GRADE,
    LAMP_POINTS,
    RATED_TABLE_LEVELS,
    RATE_STEPS,
    RATING_CANDIDATE_LIMIT,
    RATING_CHART_LIMIT,
    RATING_POINT_DECIMALS,
    SCORE_ANCHORS,
    SCRATCH_AUTO_POINTS,
    STEP_LAMP_MAX_BP_RATE,
    STEP_LAMPS,
    STEP_RANK_MAX_MISSING_RATE,
    STEP_RANKS,
    type StepLamp,
    type StepRank,
} from '@server/service/domain/rating/rating.constants'
import type { SnapshotTable } from '@server/service/domain/table-snapshot/table-snapshot.data'

/** A chart of a rated table: its level as the table writes it and what that level is worth in ★. */
export type RatedChart = { md5: string; title: string; artist: string; label: string; value: number }

/**
 * A player's best on one chart: the best lamp and the best EX of all their ranked plays of it, which need not be of one play. The stored
 * best is the play with the best lamp alone, so reading its EX would lower the rating whenever a better lamp comes with a lower score.
 */
export type RatingBest = {
    md5: string
    clear: number
    assistGrade: AssistGrade
    exScore: number
    totalNotes: number
    minbp: number
    scratchAuto: boolean
    updatedAt: number
}

export type RatingPoints = { level: number; score: number; lamp: number; total: number }

export type RatingEntry = RatedChart & { best: RatingBest; points: RatingPoints }

export type RatingStep = { kind: 'lamp'; lamp: StepLamp } | { kind: 'rank'; rank: StepRank }

export type RatingCandidate = RatedChart & { best: RatingBest | null; step: RatingStep; gain: number }

type RatingTable = Pick<SnapshotTable, 'id' | 'entries'> & { header: Pick<SnapshotTable['header'], 'symbol'> }

const EX_PER_NOTE = 2
const POINT_SCALE = 10 ** RATING_POINT_DECIMALS

const roundPoints = (value: number) => Math.round(value * POINT_SCALE) / POINT_SCALE

/**
 * Every chart of the rated tables once. A chart that several tables hold is taken at its highest value, so a chart is never counted
 * twice and adding a table never lowers anybody.
 */
export const indexRatedCharts = (tables: Iterable<RatingTable>) => {
    const charts = new Map<string, RatedChart>()
    for (const table of tables) {
        const values = RATED_TABLE_LEVELS[table.id]
        if (!values) continue
        for (const entry of table.entries) {
            const value = values[entry.level]
            if (value === undefined) continue
            const known = charts.get(entry.md5)
            if (known && known.value >= value) continue
            charts.set(entry.md5, { md5: entry.md5, title: entry.title, artist: entry.artist, label: `${table.header.symbol}${entry.level}`, value })
        }
    }
    return charts
}

/** The points of an EX rate given in twenty-sevenths of the chart's highest EX. */
const scorePointsAt = (step: number) => {
    const upper = SCORE_ANCHORS.findIndex((anchor) => step < anchor.step)
    if (upper === 0) return SCORE_ANCHORS[0].points
    const high = SCORE_ANCHORS[upper]
    if (!high) return SCORE_ANCHORS[SCORE_ANCHORS.length - 1].points
    const low = SCORE_ANCHORS[upper - 1]
    return low.points + ((step - low.step) / (high.step - low.step)) * (high.points - low.points)
}

const rateStepOf = (best: Pick<RatingBest, 'exScore' | 'totalNotes'>) =>
    best.totalNotes > 0 ? (best.exScore * RATE_STEPS) / (best.totalNotes * EX_PER_NOTE) : 0

/** The lamp a run is rated by: a SCRATCH AUTO clear stands for the lamp of the gauge it was cleared on. */
const ratedLampOf = (best: Pick<RatingBest, 'clear' | 'assistGrade' | 'scratchAuto'>): ClearLamp => {
    const lamp = clearLampFromId(best.clear)
    return best.scratchAuto && lamp === 'LightAssistEasy' ? LAMP_OF_ASSIST_GRADE[best.assistGrade] : lamp
}

const lampPointsOf = (lamp: ClearLamp, scratchAuto: boolean) => (LAMP_POINTS[lamp] ?? 0) + (scratchAuto ? SCRATCH_AUTO_POINTS : 0)

const pointsOf = (value: number, step: number, lamp: ClearLamp, scratchAuto: boolean): RatingPoints => {
    const score = roundPoints(scorePointsAt(step))
    const lampPoints = lampPointsOf(lamp, scratchAuto)
    return { level: value, score, lamp: lampPoints, total: Math.max(0, roundPoints(value + score + lampPoints)) }
}

/** What a best is worth on a chart, or null when it is no clear. */
export const ratePlay = (value: number, best: RatingBest) =>
    best.clear < MIN_CLEAR_LAMP_ID ? null : pointsOf(value, rateStepOf(best), ratedLampOf(best), best.scratchAuto)

const sumPoints = (entries: readonly RatingEntry[]) => roundPoints(entries.reduce((sum, entry) => sum + entry.points.total, 0))

const compareEntries = (left: RatingEntry, right: RatingEntry) => right.points.total - left.points.total || left.md5.localeCompare(right.md5)

/**
 * The one best per chart a rating reads: of a player's normal and SCRATCH AUTO bests the one worth more points, the normal one when they
 * are worth the same. A chart of no rated table is left out.
 */
export const pickRatedBests = (charts: ReadonlyMap<string, RatedChart>, bests: readonly RatingBest[]) => {
    const picked = new Map<string, { best: RatingBest; total: number }>()
    for (const best of bests) {
        const chart = charts.get(best.md5)
        if (!chart) continue
        const total = ratePlay(chart.value, best)?.total ?? -1
        const known = picked.get(best.md5)
        if (known && (known.total > total || (known.total === total && !known.best.scratchAuto))) continue
        picked.set(best.md5, { best, total })
    }
    return [...picked.values()].map(({ best }) => best)
}

/**
 * The player's rating: the RATING_CHART_LIMIT highest charts added up. `bests` holds one best per chart ({@link pickRatedBests}). Charts
 * of no rated table and runs that are no clear count nothing.
 */
export const ratePlayer = (charts: ReadonlyMap<string, RatedChart>, bests: readonly RatingBest[]) => {
    const rated = bests
        .flatMap((best) => {
            const chart = charts.get(best.md5)
            const points = chart ? ratePlay(chart.value, best) : null
            return chart && points ? [{ ...chart, best, points }] : []
        })
        .toSorted(compareEntries)
    const entries = rated.slice(0, RATING_CHART_LIMIT)
    const total = sumPoints(entries)
    return { total, average: entries.length > 0 ? roundPoints(total / entries.length) : 0, ratedCharts: rated.length, entries }
}

export type PlayerRating = ReturnType<typeof ratePlayer>

const nextLampOf = (lamp: ClearLamp) => STEP_LAMPS.find((candidate) => clearLampToId(candidate) > clearLampToId(lamp))

const lampStepOf = (chart: RatedChart, best: RatingBest) => {
    const lamp = nextLampOf(ratedLampOf(best))
    if (!lamp || best.minbp > best.totalNotes * STEP_LAMP_MAX_BP_RATE[lamp]) return []
    return [{ step: { kind: 'lamp', lamp } as const, total: pointsOf(chart.value, rateStepOf(best), lamp, best.scratchAuto).total }]
}

const rankStepOf = (chart: RatedChart, best: RatingBest) => {
    const current = rateStepOf(best)
    const next = SCORE_ANCHORS.find((anchor) => anchor.step > current)
    const rank = STEP_RANKS.find((candidate) => candidate === next?.rank)
    if (!next || !rank || (next.step - current) / RATE_STEPS > STEP_RANK_MAX_MISSING_RATE) return []
    return [{ step: { kind: 'rank', rank } as const, total: pointsOf(chart.value, next.step, ratedLampOf(best), best.scratchAuto).total }]
}

const FIRST_CLEAR_STEP = SCORE_ANCHORS.find((anchor) => anchor.rank === 'A')?.step ?? 0

/** A chart that is not cleared yet is offered as an EASY clear at grade A, or at the grade the player already reached on it. */
const firstClearStepOf = (chart: RatedChart, best: RatingBest | null, scratchAuto: boolean) => [
    {
        step: { kind: 'lamp', lamp: STEP_LAMPS[0] } as const,
        total: pointsOf(chart.value, Math.max(FIRST_CLEAR_STEP, best ? rateStepOf(best) : 0), STEP_LAMPS[0], scratchAuto).total,
    },
]

const averageLevelOf = (entries: readonly RatingEntry[]) => entries.reduce((sum, entry) => sum + entry.value, 0) / entries.length

/**
 * The charts that raise the total most when the player takes one step on them: the next lamp or the next grade, whichever is worth more
 * and within reach. Only charts within CANDIDATE_LEVEL_RANGE of the average level of the player's rated charts are offered, so the list
 * stays at the level the player plays. Equal gains go to the chart closest to that level.
 */
export const listCandidates = (charts: ReadonlyMap<string, RatedChart>, bests: readonly RatingBest[], rating: PlayerRating): RatingCandidate[] => {
    if (rating.entries.length === 0) return []
    const bestOf = new Map(bests.map((best) => [best.md5, best]))
    const counted = new Map(rating.entries.map((entry) => [entry.md5, entry.points.total]))
    const floor = rating.entries.length < RATING_CHART_LIMIT ? 0 : rating.entries[rating.entries.length - 1].points.total
    const level = averageLevelOf(rating.entries)
    const isScratchAutoPlayer = rating.entries.filter((entry) => entry.best.scratchAuto).length * 2 > rating.entries.length
    return [...charts.values()]
        .flatMap((chart) => {
            if (Math.abs(chart.value - level) > CANDIDATE_LEVEL_RANGE) return []
            const best = bestOf.get(chart.md5) ?? null
            const isCleared = best !== null && best.clear >= MIN_CLEAR_LAMP_ID
            const steps = isCleared
                ? [...lampStepOf(chart, best), ...rankStepOf(chart, best)]
                : firstClearStepOf(chart, best, best?.scratchAuto ?? isScratchAutoPlayer)
            const base = counted.get(chart.md5) ?? floor
            return steps
                .map(({ step, total }) => ({ ...chart, best, step, gain: roundPoints(total - base) }))
                .filter((candidate) => candidate.gain > 0)
                .toSorted((left, right) => right.gain - left.gain)
                .slice(0, 1)
        })
        .toSorted(
            (left, right) =>
                right.gain - left.gain || Math.abs(left.value - level) - Math.abs(right.value - level) || left.md5.localeCompare(right.md5),
        )
        .slice(0, RATING_CANDIDATE_LIMIT)
}
