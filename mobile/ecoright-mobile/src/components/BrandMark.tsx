import { Image } from 'react-native';

/** Use the same generated brand asset as the native app icon, not a library glyph. */
export function BrandMark({ size }: { size: number }) {
  return (
    <Image
      source={require('../../assets/icon.png')}
      style={{ width: size, height: size, borderRadius: size * 0.3 }}
      resizeMode="contain"
      accessible={false}
    />
  );
}
