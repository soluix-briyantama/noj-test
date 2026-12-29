import { afterEach, describe, expect, test } from 'vitest';

import { formatDate, formatNumber, getLocale, i18n, setLocale, t } from './i18n.svelte';

afterEach(() => {
  setLocale('en');
  localStorage.clear();
});

describe('i18n runtime locale switching and interpolation', () => {
  test('switches between en and id at runtime and updates document lang', () => {
    setLocale('en');
    expect(getLocale()).toBe('en');
    expect(i18n.locale).toBe('en');
    expect(document.documentElement.lang).toBe('en');
    expect(t('workbench.send')).toBe('Send');
    expect(t('collections.title')).toBe('Collections');

    setLocale('id');
    expect(getLocale()).toBe('id');
    expect(i18n.locale).toBe('id');
    expect(document.documentElement.lang).toBe('id');
    expect(t('workbench.send')).toBe('Kirim');
    expect(t('collections.title')).toBe('Koleksi');

    // Switch back to en
    setLocale('en');
    expect(t('workbench.send')).toBe('Send');
  });

  test('interpolates {name} and {count} placeholders in both locales', () => {
    setLocale('en');
    expect(t('collections.itemCount', { count: 12 })).toBe('12 items');
    expect(t('environments.switched', { name: 'Production' })).toBe(
      'Switched environment to Production',
    );
    expect(t('a11y.movedTo', { name: 'Step 1', position: 3 })).toBe(
      'Moved Step 1 to position 3',
    );

    setLocale('id');
    expect(t('collections.itemCount', { count: 12 })).toBe('12 item');
    expect(t('environments.switched', { name: 'Produksi' })).toBe(
      'Lingkungan dialihkan ke Produksi',
    );
    expect(t('a11y.movedTo', { name: 'Langkah 1', position: 3 })).toBe(
      'Memindahkan Langkah 1 ke posisi 3',
    );
  });

  test('falls back to raw key when translation is missing', () => {
    expect(t('nonexistent.key')).toBe('nonexistent.key');
  });

  test('formats numbers and dates via Intl for active locale', () => {
    setLocale('en');
    const enNum = formatNumber(12345.67);
    expect(enNum).toContain('12,345');

    setLocale('id');
    const idNum = formatNumber(12345.67);
    expect(idNum).toContain('12.345');

    const date = new Date(Date.UTC(2026, 0, 15));
    const formatted = formatDate(date, { year: 'numeric', month: 'short', day: 'numeric', timeZone: 'UTC' });
    expect(formatted).toContain('2026');
  });
});
