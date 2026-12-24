import type { FC, ReactNode } from 'react'
import Link from 'next/link'
import { LampStrip } from '@features/lamp/lamp-strip'
import { ScratchAutoBadge } from '@features/score/scratch-auto-badge'
import type { RatingBest } from '@entities/player.type'
import { lampLabel } from '@shared/constants/clear-lamp'
import { getDjRank } from '@shared/lib/dj-rank'
import { formatPercent, getMaxExScore } from '@shared/lib/format'

type RatingChartRowProps = {
    md5: string
    level: string
    title: string
    artist: string
    best: RatingBest | null
    emptyLabel: string
    points: ReactNode
    detail: ReactNode
}

const NO_PLAY_LAMP = 'NoPlay'

export const RatingChartRow: FC<RatingChartRowProps> = ({ md5, level, title, artist, best, emptyLabel, points, detail }) => (
    <li className='border-border hover:bg-muted/50 relative flex min-h-10 items-stretch border-b'>
        <LampStrip lamp={best?.clear ?? NO_PLAY_LAMP} assistGrade={best?.assist_grade} />
        <div className='flex min-w-0 flex-1 items-center justify-between gap-3 px-3 py-1.5'>
            <span className='text-muted-foreground w-10 shrink-0 text-xs tabular-nums'>{level}</span>
            <div className='flex min-w-0 flex-1 flex-col'>
                <Link
                    href={`/charts/${md5}`}
                    className='truncate text-xs font-medium outline-none after:absolute after:inset-0 focus-visible:underline'>
                    {title}
                </Link>
                <span className='text-muted-foreground text-2xs truncate'>{artist}</span>
            </div>
            <div className='hidden shrink-0 flex-col items-end sm:flex'>
                <span className='flex items-center gap-1 text-xs'>
                    {best?.scratch_auto && <ScratchAutoBadge />}
                    {best ? lampLabel(best.clear, best.assist_grade) : emptyLabel}
                </span>
                {best && (
                    <span className='text-muted-foreground text-2xs tabular-nums'>
                        {getDjRank(best.ex_score, getMaxExScore(best.total_notes))} · {formatPercent(best.ex_score, getMaxExScore(best.total_notes))}
                    </span>
                )}
            </div>
            <div className='flex w-44 shrink-0 flex-col items-end'>
                <span className='text-xs font-semibold tabular-nums'>{points}</span>
                <span className='text-muted-foreground text-2xs tabular-nums'>{detail}</span>
            </div>
        </div>
    </li>
)
