export type DiffKind = 'equal' | 'remove' | 'add';

export type DiffRow = {
  kind: DiffKind;
  leftLine: number | null;
  rightLine: number | null;
  leftText: string | null;
  rightText: string | null;
};

export type FileDiff = {
  leftPath: string;
  rightPath: string;
  rows: DiffRow[];
};
