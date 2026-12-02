import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { drawer } from '../lib/drawer';
import type { Task } from '../lib/generated/Task';
import { setLocale } from '../lib/i18n';
import FlowView from './FlowView.svelte';

const task = (id: string, deps: string[] = [], name = `Task ${id}`): Task => ({
  id,
  name,
  complexity: 3,
  model: null,
  effort: null,
  depends_on: deps,
  status: 'todo',
  tags: [],
  story: null,
  covers: [],
  converge: null,
  gap: null,
  body_md: '',
});

const diamond = [
  task('TASK-001'),
  task('TASK-002', ['TASK-001']),
  task('TASK-003', ['TASK-001']),
  task('TASK-004', ['TASK-002', 'TASK-003']),
];
const PLAN = 'PLAN-x-001';
const box = (c: HTMLElement, id: string) =>
  c.querySelector<SVGGElement>(`svg [role=button][data-id="${id}"]`)!;

beforeEach(() => setLocale('en'));
afterEach(() => {
  cleanup();
  drawer.close();
  location.hash = '';
});

describe('FlowView', () => {
  it('renders_one_box_per_connected_task_and_wave_labels', () => {
    const { container } = render(FlowView, { planId: PLAN, tasks: diamond });
    expect(container.querySelectorAll('svg [role=button]')).toHaveLength(4);
    expect(screen.getByText('Wave 1')).toBeTruthy();
    expect(screen.getByText('Wave 3')).toBeTruthy();
  });

  it('click_opens_task_drawer', async () => {
    location.hash = `#/plan/${PLAN}/flow`;
    const { container } = render(FlowView, { planId: PLAN, tasks: diamond });
    await fireEvent.click(box(container, 'TASK-002'));
    expect(get(drawer)[0]).toEqual({ type: 'task', plan: PLAN, task: 'TASK-002' });
    expect(location.hash).toBe(`#/plan/${PLAN}/flow`);
  });

  it('enter_key_opens_drawer', async () => {
    const { container } = render(FlowView, { planId: PLAN, tasks: diamond });
    await fireEvent.keyDown(box(container, 'TASK-003'), { key: 'Enter' });
    expect(get(drawer)).toHaveLength(1);
  });

  it('independent_strip', () => {
    const { container } = render(FlowView, {
      planId: PLAN,
      tasks: [...diamond, task('TASK-009')],
    });
    expect(screen.getByText('Independent')).toBeTruthy();
    const strip = container.querySelector('.independent')!;
    expect(strip.textContent).toContain('TASK-009');
    expect(box(container, 'TASK-009')).toBeNull();
  });

  it('shows_warnings', () => {
    render(FlowView, { planId: PLAN, tasks: [task('TASK-A', ['ZZZ'])] });
    expect(screen.getByText('TASK-A depends on ZZZ, which is not in this plan')).toBeTruthy();
  });

  it('long_name_has_full_title', () => {
    const name = 'A very long task name '.repeat(4).trim();
    const { container } = render(FlowView, {
      planId: PLAN,
      tasks: [task('TASK-001'), task('TASK-002', ['TASK-001'], name)],
    });
    const titles = [...container.querySelectorAll('title')].map((t) => t.textContent);
    expect(titles).toContain(`TASK-002 · ${name}`);
  });

  it('running_class', () => {
    const { container } = render(FlowView, {
      planId: PLAN,
      tasks: diamond,
      running: new Set(['TASK-001']),
    });
    expect(box(container, 'TASK-001').classList.contains('running')).toBe(true);
    expect(box(container, 'TASK-002').classList.contains('running')).toBe(false);
  });
});
