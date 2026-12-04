package io.github.silogos.caster.usb

import org.json.JSONObject

/**
 * The `cast-start` control message of a cable cast (usb-link.md): what the
 * cast sends, in the field order the document lists them.
 *
 * A picture cast states the encoder's configuration. An audio-only cast
 * (ADR-040) sends `video: false` instead, with no size and no frame rate,
 * and no video frame follows it. A receiver that predates the field reads the
 * message as it always did.
 */
internal data class UsbCastStart(
    val audioOnly: Boolean,
    val gameAudio: Boolean,
    val mic: Boolean,
    val width: Int = 0,
    val height: Int = 0,
    val fps: Int = 0,
) {
    fun toJson(): JSONObject = JSONObject().put("type", TYPE).put("audio", if (gameAudio) AUDIO_FORMAT else JSONObject.NULL).put("mic", mic).also {
        if (audioOnly) {
            it.put("video", false)
        } else {
            it.put("w", width).put("h", height).put("fps", fps)
        }
    }

    companion object {
        const val TYPE = "cast-start"

        /** The one game-audio format the link carries. */
        const val AUDIO_FORMAT = "pcm16-48k-stereo"

        fun picture(width: Int, height: Int, fps: Int, gameAudio: Boolean, mic: Boolean) =
            UsbCastStart(audioOnly = false, gameAudio = gameAudio, mic = mic, width = width, height = height, fps = fps)

        fun audioOnly(gameAudio: Boolean, mic: Boolean) =
            UsbCastStart(audioOnly = true, gameAudio = gameAudio, mic = mic)
    }
}
