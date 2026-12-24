import type { ClearLamp } from '@server/dto/common'

/** How many of a player's best charts are added up. */
export const RATING_CHART_LIMIT = 30

/** How many charts the "raises it most" list holds. */
export const RATING_CANDIDATE_LIMIT = 30

export const RATING_POINT_DECIMALS = 2

/** Raise this by one whenever a number below changes, so the game fetches its two rating folders again. */
export const RATING_FORMULA_VERSION = 1

/**
 * What a level of each table is worth on one scale, the ★ scale of the insane table. The Satellite and Stella values follow the
 * comparison players use between the tables (sl0 is below ★1, sl12 is about ★19, st0 is ★20 and st1 to st3 are ★21 to ★23); above st3 a
 * level is worth half a ★ up to st10 because ★24 and ★25 each cover several of them. A level that is not listed (the insane table's
 * `???`) is not rated.
 */
export const RATED_TABLE_LEVELS: Readonly<Record<string, Readonly<Record<string, number>>>> = {
    insane1: Object.fromEntries(Array.from({ length: 25 }, (_, index) => [String(index + 1), index + 1])),
    'stella-sl': { 0: 0, 1: 1.5, 2: 3, 3: 5, 4: 6.5, 5: 8.5, 6: 10.5, 7: 12, 8: 13.5, 9: 15.5, 10: 16.5, 11: 17.5, 12: 19 },
    'stella-st': { 0: 20, 1: 21, 2: 22, 3: 23, 4: 23.5, 5: 24, 6: 24.5, 7: 25, 8: 25.5, 9: 26, 10: 26.5, 11: 27, 12: 28 },
}

/** The DJ grade boundaries are twenty-sevenths of the chart's highest EX. */
export const RATE_STEPS = 27

/**
 * Points for the EX rate, in order. Between two anchors the points move in a straight line; below the first and above the last they
 * stay. AA is the zero point.
 */
export const SCORE_ANCHORS = [
    { rank: 'C', step: 12, points: -3 },
    { rank: 'B', step: 15, points: -2 },
    { rank: 'A', step: 18, points: -1 },
    { rank: 'AA', step: 21, points: 0 },
    { rank: 'AAA', step: 24, points: 2 },
    { rank: 'MAX', step: 27, points: 4 },
] as const

/** Points for the lamp. EASY is the zero point. A lamp that is not here is no clear and is not rated. */
export const LAMP_POINTS: Readonly<Partial<Record<ClearLamp, number>>> = {
    AssistEasy: -1,
    LightAssistEasy: -1,
    Easy: 0,
    Normal: 0.5,
    Hard: 1,
    ExHard: 2,
    FullCombo: 3,
    Perfect: 3,
    Max: 3,
}

/** A SCRATCH AUTO clear is read as the lamp its gauge would have given and then loses this much. */
export const SCRATCH_AUTO_POINTS = -1

/** The lamp a SCRATCH AUTO clear of each assist grade stands for. */
export const LAMP_OF_ASSIST_GRADE = ['LightAssistEasy', 'Easy', 'Normal', 'Hard', 'ExHard'] as const satisfies readonly ClearLamp[]

/** The lamps the next step goes through. CLEAR (the groove gauge) is left out because half a point is too small a step to show. */
export const STEP_LAMPS = ['Easy', 'Hard', 'ExHard', 'FullCombo'] as const satisfies readonly ClearLamp[]

export type StepLamp = (typeof STEP_LAMPS)[number]

/** The most BP per note at which each lamp is taken to be within reach; EASY always is. */
export const STEP_LAMP_MAX_BP_RATE = { Easy: Number.POSITIVE_INFINITY, Hard: 0.06, ExHard: 0.02, FullCombo: 0.005 } as const satisfies Record<
    StepLamp,
    number
>

/** The grades the next step goes through. */
export const STEP_RANKS = ['A', 'AA', 'AAA'] as const satisfies readonly (typeof SCORE_ANCHORS)[number]['rank'][]

export type StepRank = (typeof STEP_RANKS)[number]

/** The most EX rate still missing at which the next grade is taken to be within reach. */
export const STEP_RANK_MAX_MISSING_RATE = 0.05

/** How far from the average level of the player's rated charts a chart may be to be offered, in ★. */
export const CANDIDATE_LEVEL_RANGE = 1.5
