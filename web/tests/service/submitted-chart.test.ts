import { describe, expect, test } from 'bun:test'
import { submittedChartShape } from '@server/service/domain/score/submitted-chart'

const run = (mode: string, assist: string[]) => ({ mode, total_notes: 2000, options: { assist } })

describe('처음 제출되는 차트의 모드와 노트 수', () => {
    test('BATTLE 판은 양쪽에 놓기 전의 싱글 차트로 읽는다', () => {
        expect(submittedChartShape(run('BEAT_14K', ['BATTLE']))).toEqual({ mode: 'BEAT_7K', notes: 1000 })
        expect(submittedChartShape(run('BEAT_10K', ['AUTO_SCRATCH', 'BATTLE']))).toEqual({ mode: 'BEAT_5K', notes: 1000 })
    })

    test('그 밖의 판은 제출한 그대로다', () => {
        expect(submittedChartShape(run('BEAT_14K', []))).toEqual({ mode: 'BEAT_14K', notes: 2000 })
        expect(submittedChartShape(run('BEAT_7K', ['NO_MINE']))).toEqual({ mode: 'BEAT_7K', notes: 2000 })
    })
})
