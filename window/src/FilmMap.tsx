import type { MouseEvent } from 'react';
import type { Cue } from './types';

/** One colour for each language of a film, from the fish. */
export const COLORS = ['#19c3b2', '#ffd23f', '#ff6b7a', '#b9a3ff', '#ff9d5c', '#8ce0ff'];

const bars = (cues: Cue[]) =>
  cues.map((c) => `M${c.start} 0h${c.end - c.start}v1h${c.start - c.end}z`).join('');

export interface Row {
  code: string;
  name: string;
  /** Which subtitles are there. Without it, all of them. */
  texts?: (string | undefined)[];
}

/** The whole film from left to right, with a bar wherever somebody speaks. */
export function FilmMap({
  length,
  cues,
  rows,
  heard,
  at,
  onPick,
}: {
  length: number;
  cues: Cue[];
  rows: Row[];
  /** How far the listening is, from 0 to 1. */
  heard?: number;
  at?: number;
  onPick?: (ms: number) => void;
}) {
  const whole = Math.max(length, cues.at(-1)?.end ?? 0, 1);
  const pick = (e: MouseEvent) => {
    const box = e.currentTarget.getBoundingClientRect();
    onPick?.(((e.clientX - box.left) / box.width) * whole);
  };
  const waiting = bars(cues);
  return (
    <div className="map">
      {rows.map((row, i) => (
        <div className="map-row" key={row.code}>
          <span className="map-name">{row.name}</span>
          <div className="map-track" onClick={onPick && pick} data-pick={!!onPick}>
            <svg viewBox={`0 0 ${whole} 1`} preserveAspectRatio="none" aria-hidden>
              {row.texts && <path className="map-waiting" d={waiting} />}
              <path
                fill={COLORS[i % COLORS.length]}
                d={row.texts ? bars(cues.filter((_, n) => row.texts?.[n])) : waiting}
              />
            </svg>
            {i === 0 && heard !== undefined && (
              <i className="map-heard" style={{ left: `${heard * 100}%` }} />
            )}
            {at !== undefined && (
              <i className="map-at" style={{ left: `${(at / whole) * 100}%` }} />
            )}
          </div>
        </div>
      ))}
    </div>
  );
}
