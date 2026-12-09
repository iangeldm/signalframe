//! Constantes con los nombres de la versión de macOS.
//!
//! Las claves del codificador son las mismas que entendía VideoToolbox:
//! `vt::CompressionSession` las traduce a Media Foundation (`ICodecAPI`). Los
//! pesos y diseños de fuente son los de `text::Font`.

#![allow(non_snake_case, non_upper_case_globals)]

use crate::cf::CFString;
pub use crate::text::{FontDesign as NSFontDescriptorSystemDesign, NSFontWeight};

macro_rules! keys {
    ($($name:ident;)*) => {$(
        #[inline]
        pub fn $name() -> &'static CFString {
            static VALUE: CFString = CFString::from_static_str(stringify!($name));
            &VALUE
        }
    )*};
}

keys! {
    // Espacio de color de los buffers.
    kCGColorSpaceSRGB;
    kCGDisplayStreamYCbCrMatrix_ITU_R_709_2;
    kCVImageBufferColorPrimaries_ITU_R_709_2;
    kCVImageBufferTransferFunction_ITU_R_709_2;
    kCVImageBufferTransferFunction_sRGB;
    kCVImageBufferYCbCrMatrix_ITU_R_709_2;

    // Especificación del codificador.
    kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder;
    kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder;

    // Propiedades de la sesión.
    kVTCompressionPropertyKey_AllowFrameReordering;
    kVTCompressionPropertyKey_AverageBitRate;
    kVTCompressionPropertyKey_ColorPrimaries;
    kVTCompressionPropertyKey_ConstantBitRate;
    kVTCompressionPropertyKey_DataRateLimits;
    kVTCompressionPropertyKey_ExpectedFrameRate;
    kVTCompressionPropertyKey_H264EntropyMode;
    kVTCompressionPropertyKey_MaxKeyFrameInterval;
    kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration;
    kVTCompressionPropertyKey_MaximizePowerEfficiency;
    kVTCompressionPropertyKey_PrioritizeEncodingSpeedOverQuality;
    kVTCompressionPropertyKey_ProfileLevel;
    kVTCompressionPropertyKey_Quality;
    kVTCompressionPropertyKey_RealTime;
    kVTCompressionPropertyKey_TransferFunction;
    kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder;
    kVTCompressionPropertyKey_YCbCrMatrix;
    kVTEncodeFrameOptionKey_ForceKeyFrame;
    kVTH264EntropyMode_CABAC;
    kVTProfileLevel_H264_Baseline_AutoLevel;
    kVTProfileLevel_H264_High_AutoLevel;
    kVTProfileLevel_H264_Main_AutoLevel;
    kVTProfileLevel_HEVC_Main_AutoLevel;
}

// Pesos de fuente (mismos valores que AppKit).
pub fn NSFontWeightRegular() -> NSFontWeight {
    0.0
}
pub fn NSFontWeightMedium() -> NSFontWeight {
    0.23
}
pub fn NSFontWeightSemibold() -> NSFontWeight {
    0.3
}
pub fn NSFontWeightBold() -> NSFontWeight {
    0.4
}
pub fn NSFontWeightBlack() -> NSFontWeight {
    0.62
}

// Diseños de la fuente del sistema.
pub fn NSFontDescriptorSystemDesignMonospaced() -> &'static NSFontDescriptorSystemDesign {
    &NSFontDescriptorSystemDesign::Monospaced
}
pub fn NSFontDescriptorSystemDesignRounded() -> &'static NSFontDescriptorSystemDesign {
    &NSFontDescriptorSystemDesign::Rounded
}
pub fn NSFontDescriptorSystemDesignSerif() -> &'static NSFontDescriptorSystemDesign {
    &NSFontDescriptorSystemDesign::Serif
}
