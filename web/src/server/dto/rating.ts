import type { AssistGrade, ClearLamp } from '@server/dto/common'
import type { StepLamp, StepRank } from '@server/service/domain/rating/rating.constants'

export type RatingBestOutput = {
    clear: ClearLamp
    assist_grade: AssistGrade
    ex_score: number
    total_notes: number
    minbp: number
    scratch_auto: boolean
}

/** One chart that counts: its level in the table, what that is worth, and the points of the EX rate and the lamp on top of it. */
export type RatingEntryOutput = {
    md5: string
    title: string
    artist: string
    level: string
    best: RatingBestOutput
    points: { level: number; score: number; lamp: number; total: number }
}

export type RatingStepOutput = { kind: 'lamp'; lamp: StepLamp } | { kind: 'rank'; rank: StepRank }

/** One chart that would raise the total: the step to take on it and how much the total goes up by it. */
export type RatingCandidateOutput = {
    md5: string
    title: string
    artist: string
    level: string
    best: RatingBestOutput | null
    step: RatingStepOutput
    gain: number
}

/** `normal_total` is the rating of the runs without SCRATCH AUTO only; it equals `total` for a player who has none that counts. */
export type PlayerRatingOutput = {
    total: number
    normal_total: number
    average: number
    counted_charts: number
    rated_charts: number
    chart_limit: number
    entries: RatingEntryOutput[]
    candidates: RatingCandidateOutput[]
}
