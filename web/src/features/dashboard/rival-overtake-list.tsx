import type { FC, ReactNode } from 'react'
import Link from 'next/link'
import { ScratchAutoBadge } from '@features/score/scratch-auto-badge'
import type { DashboardRivals } from '@entities/dashboard.type'
import { formatChartTitle, formatCount, formatDateTime } from '@shared/lib/format'

type RivalOvertake = DashboardRivals['overtakes'][number]

type RivalOvertakeListProps = {
    rows: readonly RivalOvertake[]
    label: string
    describeScore: (row: RivalOvertake) => ReactNode
}

export const RivalOvertakeList: FC<RivalOvertakeListProps> = ({ rows, label, describeScore }) => (
    <ul aria-label={label} className='border-border flex max-h-72 flex-col overflow-y-auto border-t *:shrink-0'>
        {rows.map((row) => (
            <li
                key={`${row.player.id}:${row.chart.sha256}:${row.scratch_auto}`}
                className='border-border hover:bg-muted/50 relative flex min-h-10 items-center justify-between gap-3 border-b px-3 py-1.5'>
                <div className='flex min-w-0 flex-col'>
                    <Link
                        href={`/charts/${row.chart.sha256}`}
                        className='truncate text-xs font-medium outline-none after:absolute after:inset-0 focus-visible:underline'>
                        {formatChartTitle(row.chart)}
                    </Link>
                    <Link
                        href={`/players/${encodeURIComponent(row.player.id)}`}
                        className='text-muted-foreground text-2xs relative z-(--z-rail) w-fit max-w-full truncate hover:underline'>
                        {row.player.name}
                    </Link>
                </div>
                <div className='flex shrink-0 flex-col items-end'>
                    <span className='flex items-center gap-1 text-xs font-medium tabular-nums'>
                        {row.scratch_auto && <ScratchAutoBadge />}+{formatCount(row.ex_score - row.your_ex_score)}
                    </span>
                    <span className='text-muted-foreground text-2xs tabular-nums'>
                        {describeScore(row)} · {formatDateTime(row.overtaken_at)}
                    </span>
                </div>
            </li>
        ))}
    </ul>
)
