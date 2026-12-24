import type { AssistGrade, ClearLamp } from '@shared/constants/clear-lamp'
import type { ActivityRow } from '@entities/stats.type'

export type PlayerProfile = {
    id: string
    name: string
    total_plays: number
    rank_points: number
    extra: Record<string, unknown>
}

export type PlayerRecentRow = ActivityRow

export type PlayerRecentParams = {
    page: number
    limit: number
}

export type PlayerStats = {
    total_plays: number
    cleared: number
    lamps: { clear: ClearLamp; assist_grade: AssistGrade; count: number }[]
    scratch_auto_charts: number
}

export type PlayerPlayDay = {
    date: string
    plays: number
    play_ms: number
}

export type PlayerPlayDays = {
    days: PlayerPlayDay[]
    total_plays: number
    total_ms: number
}

export type RatingStepLamp = 'Easy' | 'Hard' | 'ExHard' | 'FullCombo'

export type RatingStepRank = 'A' | 'AA' | 'AAA'

export type RatingBest = {
    clear: ClearLamp
    assist_grade: AssistGrade
    ex_score: number
    total_notes: number
    minbp: number
    scratch_auto: boolean
}

export type RatingEntry = {
    md5: string
    title: string
    artist: string
    level: string
    best: RatingBest
    points: { level: number; score: number; lamp: number; total: number }
}

export type RatingCandidate = {
    md5: string
    title: string
    artist: string
    level: string
    best: RatingBest | null
    step: { kind: 'lamp'; lamp: RatingStepLamp } | { kind: 'rank'; rank: RatingStepRank }
    gain: number
}

export type PlayerRating = {
    total: number
    normal_total: number
    average: number
    counted_charts: number
    rated_charts: number
    chart_limit: number
    entries: RatingEntry[]
    candidates: RatingCandidate[]
}
