#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_filename_valid() {
        // Valid filenames
        assert!(validate_filename("image.jpg").is_ok());
        assert!(validate_filename("image.jpeg").is_ok());
        assert!(validate_filename("image.png").is_ok());
        assert!(validate_filename("IMAGE.JPG").is_ok());
        assert!(validate_filename("my-image.png").is_ok());
        assert!(validate_filename("image123.jpeg").is_ok());
    }

    #[test]
    fn test_validate_filename_invalid() {
        // Invalid extensions
        assert!(validate_filename("image.gif").is_err());
        assert!(validate_filename("image.bmp").is_err());
        assert!(validate_filename("image.pdf").is_err());
        assert!(validate_filename("image.txt").is_err());
        assert!(validate_filename("image").is_err());
        assert!(validate_filename("image.exe").is_err());

        // Path traversal attempts
        assert!(validate_filename("../image.jpg").is_err());
        assert!(validate_filename("../../etc/passwd").is_err());
        assert!(validate_filename("folder/image.jpg").is_err());
        assert!(validate_filename("folder\\image.jpg").is_err());
    }

    #[test]
    fn test_validate_file_size() {
        // Valid sizes
        assert!(validate_file_size(1024).is_ok());
        assert!(validate_file_size(10 * 1024 * 1024).is_ok()); // Exactly 10MB

        // Invalid sizes
        assert!(validate_file_size(10 * 1024 * 1024 + 1).is_err()); // Just over 10MB
        assert!(validate_file_size(100 * 1024 * 1024).is_err()); // Way over 10MB
    }

    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let mut output = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(1, 1)
            .write_to(&mut output, format)
            .unwrap();
        output.into_inner()
    }

    #[test]
    fn test_is_valid_image_jpeg() {
        assert!(validate_image("test.jpg", &encoded(image::ImageFormat::Jpeg)).is_ok());
    }

    #[test]
    fn test_is_valid_image_png() {
        assert!(validate_image("test.png", &encoded(image::ImageFormat::Png)).is_ok());
    }

    #[test]
    fn test_is_valid_image_invalid() {
        for bytes in [
            vec![],
            vec![0xff, 0xd8],
            b"plain text".to_vec(),
            vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a],
        ] {
            assert!(validate_image("test.png", &bytes).is_err());
        }
        assert!(validate_image("test.jpg", &encoded(image::ImageFormat::Png)).is_err());
    }
}
