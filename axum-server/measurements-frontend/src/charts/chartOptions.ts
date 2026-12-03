import type { ChartOptions, TooltipItem, ChartDataset, Point } from 'chart.js'
import * as O from 'fp-ts/Option'
import { isPoint } from './utils'
import { MAXIMUM_LABEL, MINIMUM_LABEL } from './constants'
import { pipe } from 'fp-ts/lib/function'

interface Colors {
  textColor: string
  gridColor: string
}

interface MeasurementAxisMinMax {
  min: number
  max: number
}

type Extactor<T> = (t: T) => number

interface MinMaxExtractor<T> {
  minExtract: Extactor<T>
  maxExtract: Extactor<T>
}

function timeAxis(
  textColor: string,
  gridColor: string,
): any /* eslint-disable-line @typescript-eslint/no-explicit-any */ {
  return {
    type: 'time' as const,
    time: {
      unit: 'hour' as const,
      tooltipFormat: 'M/d/yyyy, h:mm:ss a',
    },
    ticks: {
      source: 'auto' as const,
      autoSkip: false,
      minRotation: 0,
      maxRotation: 0,
      color: textColor,
      callback(
        this: unknown,
        value: string | number | Date,
        index: number,
        ticks: TooltipItem<'line'>[],
      ) {
        let t: number
        if (typeof value === 'number') t = value
        else if (value instanceof Date) t = value.getTime()
        else {
          const n = Number(value)
          t = Number.isFinite(n) ? n : Date.parse(String(value))
        }
        let middleTimestampAt = Math.trunc(ticks.length / 2)
        middleTimestampAt =
          middleTimestampAt % 2 == 1 ? Math.max(middleTimestampAt - 1, 0) : middleTimestampAt
        if (index == 0 || index === middleTimestampAt || index == ticks.length - 1) {
          return new Date(t).toLocaleTimeString('en-US', {
            hour: '2-digit',
            minute: '2-digit',
            hour12: true,
          })
        }
        return ''
      },
    },
    grid: {
      color: gridColor,
    },
  }
}

export function calculateMeasurementAxisMinMax<T>(
  measurements: T[],
  defaultMinMax: MeasurementAxisMinMax,
  extractor: MinMaxExtractor<T>,
): MeasurementAxisMinMax {
  if (measurements.length === 0) {
    return defaultMinMax
  }
  const minimumMeasurementsForType = measurements.map(extractor.minExtract)
  const maximumMeasurementsForType = measurements.map(extractor.maxExtract)

  const minMeasured = Math.floor(Math.min(...minimumMeasurementsForType))
  const maxMeasured = Math.ceil(Math.max(...maximumMeasurementsForType))

  if (maxMeasured - minMeasured <= 1) {
    return {
      min: minMeasured - 1,
      max: maxMeasured + 1,
    }
  }

  return {
    min: minMeasured,
    max: maxMeasured,
  }
}

function pointAtIndexInDataset(
  dataset: ChartDataset,
  chartLabel: string,
  index: number,
): O.Option<Point> {
  if (dataset.label == chartLabel) {
    const value = dataset.data[index]
    if (isPoint(value)) {
      return O.some(value)
    }
  }
  return O.none
}

export function generateChartOptions(
  title: string,
  yAxisMinMax: MeasurementAxisMinMax,
  stepSize: number,
  colors: Colors,
): ChartOptions<'line'> {
  return {
    responsive: true,
    maintainAspectRatio: false,
    scales: {
      x: timeAxis(colors.textColor, colors.gridColor),
      y: {
        title: {
          color: colors.textColor,
          display: true,
          text: title,
        },
        min: yAxisMinMax.min,
        max: yAxisMinMax.max,
        ticks: { color: colors.textColor, stepSize: stepSize },
        grid: {
          color: colors.gridColor,
        },
      },
    },
    interaction: {
      mode: 'index',
      intersect: false,
    },
    plugins: {
      legend: {
        labels: {
          color: colors.textColor,
          filter: function (legendItem) {
            return ![MINIMUM_LABEL, MAXIMUM_LABEL].includes(legendItem.text)
          },
        },
        onClick: () => { },
      },
      tooltip: {
        filter: (item) => {
          if (item.dataset.label) {
            return ![MINIMUM_LABEL, MAXIMUM_LABEL].includes(item.dataset.label)
          }
          return false
        },
        bodyAlign: 'center',
        titleAlign: 'center',
        callbacks: {
          afterBody: (items) => {
            if (items.length > 0 && items[0] != undefined) {
              const index = items[0].dataIndex
              const datasets = items[0].chart.data.datasets
              let maximum: O.Option<Point> = O.none
              let minimum: O.Option<Point> = O.none
              for (const set of datasets) {
                maximum = pipe(
                  maximum,
                  O.orElse(() => pointAtIndexInDataset(set, MAXIMUM_LABEL, index)),
                )
                minimum = pipe(
                  minimum,
                  O.orElse(() => pointAtIndexInDataset(set, MINIMUM_LABEL, index)),
                )
              }
              if (O.isSome(minimum) && O.isSome(maximum)) {
                return `(${minimum.value.y}, ${maximum.value.y})`
              }
            }
            return ''
          },
        },
      },
    },
  }
}

export const tension = 0.4
