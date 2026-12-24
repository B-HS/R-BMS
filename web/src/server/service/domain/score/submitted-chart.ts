import type { ScoreSubmissionInput } from '@server/dto/score'

export const BATTLE_ASSIST_TAG = 'BATTLE'

const BATTLE_SIDES = 2

const SINGLE_MODE_OF_BATTLE: Readonly<Record<string, string>> = { BEAT_10K: 'BEAT_5K', BEAT_14K: 'BEAT_7K' }

type SubmittedRun = Pick<ScoreSubmissionInput, 'mode' | 'total_notes'> & { options: Pick<ScoreSubmissionInput['options'], 'assist'> }

/**
 * The mode and the note count a chart nobody has submitted before is stored with, read off the run that names it. A BATTLE run is
 * a single chart dealt to both sides, played in the double mode with every note twice: the chart is the single one it was made of.
 */
export const submittedChartShape = ({ mode, total_notes, options }: SubmittedRun) => {
    const singleMode = SINGLE_MODE_OF_BATTLE[mode]
    if (!singleMode || !options.assist.includes(BATTLE_ASSIST_TAG)) return { mode, notes: total_notes }
    return { mode: singleMode, notes: total_notes / BATTLE_SIDES }
}
