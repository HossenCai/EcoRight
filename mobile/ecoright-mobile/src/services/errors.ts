import { ApiError } from './api';
import type { TKey } from '../i18n';

/**
 * Turns a failed scan into a message the user can act on.
 *
 * A model outage is not the same thing as an unusable photo, but both used to
 * show "the server could not process this image" — which sent people looking
 * for the wrong fix. The API sends `error_code`; fall back to the status when
 * a proxy answered instead of the API.
 */
export function classifyErrorKey(error: unknown): TKey {
  if (!(error instanceof ApiError)) return 'errorNetwork';
  if (error.code === 'IMAGE_UNAVAILABLE') return 'errorImageExpired';
  if (error.status === 413) return 'errorTooLarge';
  if (error.code === 'MISSING_IMAGE' || error.status === 400) return 'errorBadImage';
  if (error.code === 'LLM_ERROR' || error.status === 503 || error.status === 429) return 'errorBusy';
  return 'errorServer';
}

/** One line for the device log, with the detail the UI deliberately hides. */
export function describeClassifyError(error: unknown): string {
  if (error instanceof ApiError) {
    return `status=${error.status} code=${error.code || '-'} message=${error.message}`;
  }
  return error instanceof Error ? error.message : String(error);
}
