export type DiffKind = 'equal' | 'remove' | 'add' | 'change';

export type DiffSegment = {
  text: string;
  changed: boolean;
  codePointHint: string | null;
};

export type DiffRow = {
  kind: DiffKind;
  leftLine: number | null;
  rightLine: number | null;
  leftText: string | null;
  rightText: string | null;
  leftSegments: DiffSegment[];
  rightSegments: DiffSegment[];
  leftTerminated: boolean;
  rightTerminated: boolean;
};

export type FileDiff = {
  leftPath: string;
  rightPath: string;
  rows: DiffRow[];
};
