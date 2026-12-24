import { z } from 'zod'

export const rivalOvertakeOutputSchema = z.object({
    player: z.object({ id: z.string(), name: z.string() }),
    chart: z.object({ md5: z.string(), sha256: z.string(), title: z.string(), artist: z.string() }),
    ex_score: z.number().int().min(0),
    your_ex_score: z.number().int().min(0),
    scratch_auto: z.boolean(),
    overtaken_at: z.number().int(),
})

export const rivalOvertakeListOutputSchema = z.object({ overtakes: z.array(rivalOvertakeOutputSchema) })

export type RivalOvertakeOutput = z.infer<typeof rivalOvertakeOutputSchema>
export type RivalOvertakeListOutput = z.infer<typeof rivalOvertakeListOutputSchema>
