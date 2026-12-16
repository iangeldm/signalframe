//! Constantes con los nombres de la versión de macOS.
//!
//! Las claves del codificador son las mismas que entendía VideoToolbox:
//! `encoder::CompressionSession` las traduce a Media Foundation (`ICodecAPI`). Los
//! pesos y diseños de fuente son los de `text::Font`.

#![allow(non_snake_case, non_upper_case_globals)]

use crate::props::PropKey;
pub use crate::text::{FontDesign as FontDesign, FontWeight};

macro_rules! keys {
    ($($name:ident => $value:literal;)*) => {$(
        #[inline]
        pub fn $name() -> &'static PropKey {
            static VALUE: PropKey = PropKey::from_static_str($value);
            &VALUE
        }
    )*};
}

keys! {
    // Espacio de color de los buffers.
    color_color_space_srgb => "ColorSpaceSRGB";
    color_display_stream_y_cb_cr_matrix_itu_r_709_2 => "DisplayStreamYCbCrMatrix_ITU_R_709_2";
    color_color_primaries_itu_r_709_2 => "ColorPrimaries_ITU_R_709_2";
    color_transfer_function_itu_r_709_2 => "TransferFunction_ITU_R_709_2";
    color_transfer_function_s_rgb => "TransferFunction_sRGB";
    color_y_cb_cr_matrix_itu_r_709_2 => "YCbCrMatrix_ITU_R_709_2";

    // Especificación del codificador.
    spec_enable_hardware_accelerated_video_encoder => "EnableHardwareAcceleratedVideoEncoder";
    spec_require_hardware_accelerated_video_encoder => "RequireHardwareAcceleratedVideoEncoder";

    // Propiedades de la sesión.
    key_allow_frame_reordering => "AllowFrameReordering";
    key_average_bit_rate => "AverageBitRate";
    key_color_primaries => "ColorPrimaries";
    key_constant_bit_rate => "ConstantBitRate";
    key_data_rate_limits => "DataRateLimits";
    key_expected_frame_rate => "ExpectedFrameRate";
    key_h264_entropy_mode => "H264EntropyMode";
    key_max_key_frame_interval => "MaxKeyFrameInterval";
    key_max_key_frame_interval_duration => "MaxKeyFrameIntervalDuration";
    key_maximize_power_efficiency => "MaximizePowerEfficiency";
    key_prioritize_encoding_speed_over_quality => "PrioritizeEncodingSpeedOverQuality";
    key_profile_level => "ProfileLevel";
    key_quality => "Quality";
    key_real_time => "RealTime";
    key_transfer_function => "TransferFunction";
    key_using_hardware_accelerated_video_encoder => "UsingHardwareAcceleratedVideoEncoder";
    key_y_cb_cr_matrix => "YCbCrMatrix";
    option_force_key_frame => "ForceKeyFrame";
    entropy_cabac => "CABAC";
    profile_h264_baseline => "H264_Baseline";
    profile_h264_high => "H264_High";
    profile_h264_main => "H264_Main";
    profile_hevc_main => "HEVC_Main";
}

// Pesos de fuente (mismos valores que AppKit).
pub fn font_weight_regular() -> FontWeight {
    0.0
}
pub fn font_weight_medium() -> FontWeight {
    0.23
}
pub fn font_weight_semibold() -> FontWeight {
    0.3
}
pub fn font_weight_bold() -> FontWeight {
    0.4
}
pub fn font_weight_black() -> FontWeight {
    0.62
}

// Diseños de la fuente del sistema.
pub fn font_design_monospaced() -> &'static FontDesign {
    &FontDesign::Monospaced
}
pub fn font_design_rounded() -> &'static FontDesign {
    &FontDesign::Rounded
}
pub fn font_design_serif() -> &'static FontDesign {
    &FontDesign::Serif
}
