import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type { FileDiff, DiffRow, DiffSegment } from './diff';
import { listenForDroppedFiles } from './drop';

type ViewMode = 'side-by-side' | 'unified';

function displayName(path: string) {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

export function App() {
  const [comparison, setComparison] = useState<FileDiff | null>(null);
  const [view, setView] = useState<ViewMode>('side-by-side');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    void listenForDroppedFiles((paths) => {
      if (active) void comparePaths(paths);
    }).then((cleanup) => {
      if (active) unlisten = cleanup;
      else cleanup();
    }).catch(() => {
      // Drag and drop is only available in the desktop runtime.
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  async function comparePaths(paths: string[]) {
    setError('');
    if (paths.length !== 2) {
      setError('Drop exactly two files to compare.');
      return;
    }
    setBusy(true);
    try {
      const result = await invoke<FileDiff>('compare_files', {
        leftPath: paths[0],
        rightPath: paths[1],
      });
      setComparison(result);
      setView('side-by-side');
    } catch (cause) {
      const message = typeof cause === 'string' ? cause : cause instanceof Error ? cause.message : 'The files could not be compared.';
      setError(`${message} Your files were not changed.`);
    } finally {
      setBusy(false);
    }
  }

  async function chooseFiles() {
    setError('');
    try {
      const left = await open({ multiple: false, directory: false, title: 'Choose the first file' });
      if (typeof left !== 'string') return;
      const right = await open({ multiple: false, directory: false, title: 'Choose the second file' });
      if (typeof right !== 'string') return;
      await comparePaths([left, right]);
    } catch (cause) {
      const message = typeof cause === 'string' ? cause : 'The file chooser could not be opened.';
      setError(`${message} Your files were not changed.`);
    }
  }

  return (
    <main className="app-shell">
      <header className="topbar">
        <div className="brand" aria-label="Differ">
          <span className="brand-mark" aria-hidden="true"><i /><i /></span>
          <span>Differ</span>
        </div>
        <div className="top-actions">
          <span className="local-badge"><span aria-hidden="true" /> Local files</span>
          <button className="choose-button" onClick={() => void chooseFiles()} disabled={busy}>
            <span aria-hidden="true">＋</span> Choose files
          </button>
        </div>
      </header>

      <section className="workspace" aria-label="File comparison">
        {error && <div role="alert" className="error-banner"><span aria-hidden="true">!</span>{error}</div>}
        {!comparison ? (
          <div className="empty-state">
            <div className="empty-art" aria-hidden="true">
              <div className="paper paper-left"><span /><span /><span /></div>
              <div className="compare-glyph">↔</div>
              <div className="paper paper-right"><span /><span /><span /></div>
            </div>
            <p className="eyebrow">A clearer view of what changed</p>
            <h1>Compare two files</h1>
            <p className="empty-copy">Choose two local text files, or drop them anywhere in this window.</p>
            <button className="primary-button" onClick={() => void chooseFiles()} disabled={busy}>
              {busy ? 'Comparing…' : 'Choose files'} <span aria-hidden="true">→</span>
            </button>
            <p className="privacy-note"><span aria-hidden="true">⌁</span> Files stay on this device and are never modified.</p>
          </div>
        ) : (
          <div className="comparison">
            <div className="comparison-heading">
              <div>
                <p className="eyebrow">Text comparison</p>
                <h1>{displayName(comparison.leftPath)} <span aria-hidden="true">↔</span> {displayName(comparison.rightPath)}</h1>
              </div>
              <div className="view-switch" role="group" aria-label="Diff view">
                <button aria-pressed={view === 'side-by-side'} onClick={() => setView('side-by-side')}>Side by side</button>
                <button aria-label="Unified" aria-pressed={view === 'unified'} onClick={() => setView('unified')}>Unified</button>
              </div>
            </div>
            {view === 'side-by-side' ? <SideBySide diff={comparison} /> : <Unified rows={comparison.rows} />}
          </div>
        )}
      </section>
      <footer className="statusbar"><span><b /> Ready</span><span>Read-only comparison</span></footer>
    </main>
  );
}

function Line({ number, text, segments, terminated, kind }: { number: number | null; text: string | null; segments: DiffSegment[]; terminated: boolean; kind: string }) {
  return (
    <div className={`diff-line ${kind}`}>
      <span className="line-number">{number ?? ''}</span>
      <span className="line-mark" aria-hidden="true">{kind === 'add' ? '+' : kind === 'remove' ? '−' : ' '}</span>
      <code>{segments.length ? segments.map((segment, index) => segment.changed ? <mark key={index} title={`Code point ${segment.codePointHint}`}>{segment.text}</mark> : <span key={index}>{segment.text}</span>) : text ?? ''}{text !== null && !terminated && <span className="missing-newline" title="No final newline">EOF</span>}</code>
    </div>
  );
}

function SideBySide({ diff }: { diff: FileDiff }) {
  return (
    <section className="diff-grid" aria-label="Side-by-side diff">
      <div className="file-pane"><div className="file-name"><span className="file-dot removed" />{displayName(diff.leftPath)}</div>{diff.rows.map((row, index) => <Line key={`l-${index}`} number={row.leftLine} text={row.leftText} segments={row.leftSegments} terminated={row.leftTerminated} kind={row.kind === 'add' ? 'empty' : row.kind === 'change' ? 'remove' : row.kind} />)}</div>
      <div className="file-pane"><div className="file-name"><span className="file-dot added" />{displayName(diff.rightPath)}</div>{diff.rows.map((row, index) => <Line key={`r-${index}`} number={row.rightLine} text={row.rightText} segments={row.rightSegments} terminated={row.rightTerminated} kind={row.kind === 'remove' ? 'empty' : row.kind === 'change' ? 'add' : row.kind} />)}</div>
    </section>
  );
}

function Unified({ rows }: { rows: DiffRow[] }) {
  return <section className="unified-pane" aria-label="Unified diff">{rows.flatMap((row, index) => row.kind === 'equal' ? [<Line key={`e-${index}`} number={row.leftLine} text={row.leftText} segments={row.leftSegments} terminated={row.leftTerminated} kind="equal" />] : row.kind === 'remove' ? [<Line key={`r-${index}`} number={row.leftLine} text={row.leftText} segments={row.leftSegments} terminated={row.leftTerminated} kind="remove" />] : row.kind === 'add' ? [<Line key={`a-${index}`} number={row.rightLine} text={row.rightText} segments={row.rightSegments} terminated={row.rightTerminated} kind="add" />] : [<Line key={`r-${index}`} number={row.leftLine} text={row.leftText} segments={row.leftSegments} terminated={row.leftTerminated} kind="remove" />, <Line key={`a-${index}`} number={row.rightLine} text={row.rightText} segments={row.rightSegments} terminated={row.rightTerminated} kind="add" />])}</section>;
}
