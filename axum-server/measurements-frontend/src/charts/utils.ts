import type { Point } from 'chart.js'

export function isPoint(value: unknown): value is Point {
  return (
    value !== null &&
    typeof value === 'object' &&
    'x' in value &&
    'y' in value &&
    typeof (value as Point).x === 'number' &&
    typeof (value as Point).y === 'number'
  )
}
