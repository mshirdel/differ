import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import type { FileDiff } from './diff';

const { open, invoke, registerDrop } = vi.hoisted(() => ({
  open: vi.fn(),
  invoke: vi.fn(),
  registerDrop: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({ open }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('./drop', () => ({ listenForDroppedFiles: registerDrop }));

const fixture: FileDiff = {
  leftPath: '/work/old.txt',
  rightPath: '/work/new.txt',
  rows: [
    { kind: 'equal', leftLine: 1, rightLine: 1, leftText: 'same', rightText: 'same', leftSegments: [{ text: 'same', changed: false, codePointHint: null }], rightSegments: [{ text: 'same', changed: false, codePointHint: null }], leftTerminated: true, rightTerminated: true },
    { kind: 'remove', leftLine: 2, rightLine: null, leftText: 'before', rightText: null, leftSegments: [{ text: 'before', changed: false, codePointHint: null }], rightSegments: [], leftTerminated: true, rightTerminated: false },
    { kind: 'add', leftLine: null, rightLine: 2, leftText: null, rightText: 'after', leftSegments: [], rightSegments: [{ text: 'after', changed: false, codePointHint: null }], leftTerminated: false, rightTerminated: true },
  ],
};

describe('file comparison', () => {
  afterEach(cleanup);

  beforeEach(() => {
    open.mockReset();
    invoke.mockReset().mockResolvedValue(fixture);
    registerDrop.mockReset().mockImplementation(() => Promise.resolve(() => {}));
  });

  it('opens two local files and starts in a side-by-side diff', async () => {
    const user = userEvent.setup();
    open.mockResolvedValueOnce('/work/old.txt').mockResolvedValueOnce('/work/new.txt');
    render(<App />);

    await user.click(screen.getAllByRole('button', { name: 'Choose files' })[0]);

    expect(invoke).toHaveBeenCalledWith('compare_files', {
      leftPath: '/work/old.txt',
      rightPath: '/work/new.txt',
    });
    expect(await screen.findByRole('heading', { name: 'old.txt new.txt' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Side-by-side diff' })).toBeInTheDocument();
    expect(screen.getByText('before')).toBeInTheDocument();
    expect(screen.getByText('after')).toBeInTheDocument();
  });

  it('switches the same comparison to unified view', async () => {
    const user = userEvent.setup();
    open.mockResolvedValueOnce('/work/old.txt').mockResolvedValueOnce('/work/new.txt');
    render(<App />);

    await user.click(screen.getAllByRole('button', { name: 'Choose files' })[0]);
    await user.click(screen.getByRole('button', { name: 'Unified' }));

    expect(screen.getByRole('region', { name: 'Unified diff' })).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'Unified diff' })).getByText('before')).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'Unified diff' })).getByText('after')).toBeInTheDocument();
  });

  it('opens a dropped pair of files', async () => {
    render(<App />);
    await waitFor(() => expect(registerDrop).toHaveBeenCalledOnce());
    const onDrop = registerDrop.mock.calls[0][0] as (paths: string[]) => void;
    onDrop(['/work/old.txt', '/work/new.txt']);

    expect(await screen.findByRole('heading', { name: 'old.txt new.txt' })).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith('compare_files', {
      leftPath: '/work/old.txt',
      rightPath: '/work/new.txt',
    });
  });

  it('shows a clear error when a selected file is unsupported', async () => {
    const user = userEvent.setup();
    open.mockResolvedValueOnce('/work/image.png').mockResolvedValueOnce('/work/new.txt');
    invoke.mockRejectedValueOnce('Unsupported file: image.png is not valid text.');
    render(<App />);

    await user.click(screen.getAllByRole('button', { name: 'Choose files' })[0]);

    expect(await screen.findByRole('alert')).toHaveTextContent('image.png is not valid text');
    expect(screen.getByText(/Your files were not changed/)).toBeInTheDocument();
  });

  it('requires exactly two dropped files', async () => {
    render(<App />);
    await waitFor(() => expect(registerDrop).toHaveBeenCalledOnce());
    const onDrop = registerDrop.mock.calls[0][0] as (paths: string[]) => void;
    onDrop(['/work/only.txt']);

    expect(await screen.findByRole('alert')).toHaveTextContent('Drop exactly two files');
    expect(invoke).not.toHaveBeenCalled();
  });

  it('renders aligned changed lines with inline and code point hints', async () => {
    const user = userEvent.setup();
    const changed: FileDiff = {
      leftPath: '/work/old.txt',
      rightPath: '/work/new.txt',
      rows: [{
        kind: 'change', leftLine: 1, rightLine: 1, leftText: 'a', rightText: 'а',
        leftSegments: [{ text: 'a', changed: true, codePointHint: 'U+0061' }],
        rightSegments: [{ text: 'а', changed: true, codePointHint: 'U+0430' }],
        leftTerminated: false, rightTerminated: false,
      }],
    };
    invoke.mockResolvedValueOnce(changed);
    open.mockResolvedValueOnce('/work/old.txt').mockResolvedValueOnce('/work/new.txt');
    render(<App />);

    await user.click(screen.getAllByRole('button', { name: 'Choose files' })[0]);

    expect(await screen.findByTitle('Code point U+0061')).toHaveTextContent('a');
    expect(screen.getByTitle('Code point U+0061')).toBeInTheDocument();
    expect(screen.getByTitle('Code point U+0430')).toBeInTheDocument();
    expect(screen.getAllByTitle('No final newline')).toHaveLength(2);

    await user.click(screen.getByRole('button', { name: 'Unified' }));

    expect(screen.getAllByRole('mark')).toHaveLength(2);
  });
});
