import { describe, it, expect } from 'vitest';
import { catalogVersion } from './FirstRunWizard';
import type { PackagesConfig } from '../types/services';

// Spec 007 (FR-019): wizard version labels come from the loaded catalog.
const catalog = {
  php: [
    { id: 'php-8.5', version: '8.5.14' },
    { id: 'php-8.4', version: '8.4.29' },
  ],
  mysql: [{ id: 'mysql-8.4', version: '8.4.14' }],
  mariadb: [],
  postgresql: [],
  phpmyadmin: [{ id: 'phpmyadmin-5.2', version: '5.2.3' }],
  adminer: [],
  ngrok: [],
  composer: [],
} as unknown as PackagesConfig;

describe('catalogVersion', () => {
  it('returns the catalog version for the selected id', () => {
    expect(catalogVersion(catalog, 'php', 'php-8.4')).toBe('8.4.29');
    expect(catalogVersion(catalog, 'mysql', 'mysql-8.4')).toBe('8.4.14');
  });

  it('is undefined when the catalog is not loaded or the id is unknown', () => {
    expect(catalogVersion(null, 'php', 'php-8.4')).toBeUndefined();
    expect(catalogVersion(catalog, 'php', 'php-7.4')).toBeUndefined();
    expect(catalogVersion(catalog, 'nope', 'x')).toBeUndefined();
  });
});
