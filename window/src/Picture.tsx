import { useEffect, useState, type ReactNode } from 'react';
import { backend } from './backend';

/** A moment of the film, and what is said in it. */
export function Picture({
  film,
  at,
  width,
  children,
}: {
  film: string | null;
  at: number;
  width: number;
  children?: ReactNode;
}) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!film) return;
    let gone = false;
    // Whoever runs through the lines with the arrow keys doesn't want a picture of each.
    const timer = setTimeout(() => {
      backend.picture(film, at, width).then(
        (picture) => gone || setUrl(URL.createObjectURL(picture)),
        () => {},
      );
    }, 80);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  }, [film, at, width]);
  useEffect(() => () => void (url && URL.revokeObjectURL(url)), [url]);
  return (
    <div className="screen">
      {url && <img src={url} alt="" />}
      {children}
    </div>
  );
}
