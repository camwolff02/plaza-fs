// SPDX-License-Identifier: AGPL-3.0-only
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { Client } from '../api';
import ShareSheet from './ShareSheet.svelte';

function setup(path = '') {
  const share = vi.fn(async () => ({ op_id: 'op1', invitation: 'plaza-invite-abc' }));
  const client = { share } as unknown as Client;
  const onclose = vi.fn();
  render(ShareSheet, { client, folderId: 'f1', name: 'Photos', path, onclose });
  return { share, onclose };
}

describe('ShareSheet', () => {
  it('offers three roles and starts at Can view', () => {
    setup();
    expect(screen.getByRole('radio', { name: 'Can view' })).toBeChecked();
    expect(screen.getByRole('radio', { name: 'Can edit' })).not.toBeChecked();
    expect(screen.getByRole('radio', { name: 'Can manage' })).not.toBeChecked();
  });

  // verifies REQ-UI-001
  it('shares the whole folder at the chosen role and shows the invitation', async () => {
    const user = userEvent.setup();
    const { share } = setup();
    await user.click(screen.getByRole('radio', { name: 'Can edit' }));
    expect(screen.getByRole('radio', { name: 'Can edit' })).toBeChecked();
    expect(screen.getByText(/add, change and delete/i)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Create invitation' }));
    expect(share).toHaveBeenCalledWith('f1', { role: 'editor' });
    expect(await screen.findByLabelText('Invitation')).toHaveValue('plaza-invite-abc');
  });

  it('limits the invitation to one file when given a path', async () => {
    const user = userEvent.setup();
    const { share } = setup('docs/a.txt');
    await user.click(screen.getByRole('radio', { name: 'Can manage' }));
    await user.click(screen.getByRole('button', { name: 'Create invitation' }));
    expect(share).toHaveBeenCalledWith('f1', { role: 'manager', path_prefix: 'docs/a.txt' });
  });

  it('moves the role with arrow keys and closes on Escape', async () => {
    const user = userEvent.setup();
    const { onclose } = setup();
    screen.getByRole('radio', { name: 'Can view' }).focus();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByRole('radio', { name: 'Can edit' })).toBeChecked();
    await user.keyboard('{Escape}');
    expect(onclose).toHaveBeenCalled();
  });
});
