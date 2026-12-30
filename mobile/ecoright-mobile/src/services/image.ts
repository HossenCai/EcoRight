import { ImageManipulator, SaveFormat } from 'expo-image-manipulator';
import type { PickedImage } from '../types';

/** Longest edge kept when a picked image is re-encoded. */
const MAX_EDGE = 1600;

/**
 * Normalise a picked photo before upload.
 *
 * Every image is re-encoded to JPEG, not only large ones. Re-encoding:
 * - strips EXIF metadata, including the GPS coordinates a phone camera embeds,
 *   so the stored photo does not carry location history the user never chose
 *   to share;
 * - bounds the upload size and removes format surprises (HEIC, oversized PNG);
 * - keeps the server's body limit and LLM latency predictable.
 *
 * A manipulation failure returns the original image rather than blocking the
 * scan; the server still validates the upload.
 */
export async function prepareImageForUpload(image: PickedImage): Promise<PickedImage> {
  try {
    const context = ImageManipulator.manipulate(image.uri, {
      maxWidth: MAX_EDGE,
      maxHeight: MAX_EDGE,
    });
    const rendered = await context.renderAsync();
    const saved = await rendered.saveAsync({ compress: 0.8, format: SaveFormat.JPEG });

    return {
      uri: saved.uri,
      fileName: `photo-${Date.now()}.jpg`,
      mimeType: 'image/jpeg',
    };
  } catch {
    return image;
  }
}
