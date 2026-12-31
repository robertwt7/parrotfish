import { useEffect, useMemo, useRef, useState } from 'react';
import type { Language } from './types';
import { ownName } from './words';

/** A button that opens a list to search and pick a language from. */
export function AddLanguage({
  languages,
  without,
  label,
  onPick,
}: {
  languages: Language[];
  without: string[];
  label: string;
  onPick: (code: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [at, setAt] = useState(0);
  const box = useRef<HTMLDivElement>(null);

  const names = useMemo(() => languages.map((l) => ({ ...l, own: ownName(l.code) })), [languages]);
  const words = search.trim().toLowerCase();
  const found = names
    .filter((l) => !without.includes(l.code))
    .filter((l) => !words || [l.name, l.own, l.code].some((n) => n?.toLowerCase().includes(words)))
    .sort(
      (a, b) =>
        Number(b.name.toLowerCase().startsWith(words)) -
        Number(a.name.toLowerCase().startsWith(words)),
    );

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    window.addEventListener('pointerdown', away);
    return () => window.removeEventListener('pointerdown', away);
  }, [open]);
  useEffect(() => {
    // In braces: newer browsers return a promise here, and React would call it when it cleans up.
    box.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
  }, [at, search]);

  const pick = (code?: string) => {
    if (!code) return;
    onPick(code);
    setSearch('');
    setAt(0);
    setOpen(false);
  };

  return (
    <div className="add" ref={box}>
      <button className="add-button" aria-expanded={open} onClick={() => setOpen(!open)}>
        {label}
      </button>
      {open && (
        <div className="add-list">
          <input
            autoFocus
            value={search}
            placeholder="Search a language"
            aria-label="Search a language"
            onChange={(e) => (setSearch(e.target.value), setAt(0))}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') setAt(Math.min(at + 1, found.length - 1));
              else if (e.key === 'ArrowUp') setAt(Math.max(at - 1, 0));
              else if (e.key === 'Enter') pick(found[at]?.code);
              else if (e.key === 'Escape') setOpen(false);
              else return;
              e.preventDefault();
            }}
          />
          <ul role="listbox">
            {found.map((l, i) => (
              <li
                key={l.code}
                role="option"
                aria-selected={i === at}
                onPointerEnter={() => setAt(i)}
                onClick={() => pick(l.code)}
              >
                <span>{l.name}</span>
                {l.own && l.own !== l.name && <span lang={l.code}>{l.own}</span>}
              </li>
            ))}
            {!found.length && <li className="add-none">No language with that name</li>}
          </ul>
        </div>
      )}
    </div>
  );
}
