import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { CircleCheckIcon, InfoIcon } from '../../ui/icons';
import { BanIcon, Columns2Icon, PlayIcon, statusIcon } from './work-icons';

describe('ícones do Trabalho', () => {
  it('os ícones locais desenham um svg', () => {
    const { container } = render(
      <>
        <Columns2Icon />
        <PlayIcon />
        <BanIcon />
      </>,
    );
    expect(container.querySelectorAll('svg')).toHaveLength(3);
  });

  it('cada status tem o seu ícone', () => {
    expect(statusIcon('in_progress')).toBe(PlayIcon);
    expect(statusIcon('cancelled')).toBe(BanIcon);
    expect(statusIcon('done')).toBe(CircleCheckIcon);
    expect(statusIcon('xyz')).toBe(InfoIcon);
  });
});
