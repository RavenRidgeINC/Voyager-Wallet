package com.ravenridge.voyager

import android.text.InputType
import android.view.inputmethod.EditorInfo
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.PlatformTextInputMethodRequest
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType

private const val SECRET_CLEARED = "Cleared a possible recovery phrase or private key. Voyager only needs public addresses."
private const val MAX_TYPED = 256
private const val SECRET = "secret"

/** What a field is for decides what the keyboard offers. */
internal enum class Input { ADDRESS, AMOUNT, NAME }

/** Somebody pasted into this field or left it, so its problems can be named without interrupting them. */
internal fun Fields.tried(field: String) = this["tried $field"].isNotEmpty()
internal fun Fields.setTried(field: String, tried: Boolean = true) {
    this["tried $field"] = if (tried) "yes" else ""
}

/** The field that gets the cursor next. */
private const val CURSOR = "cursor"
internal fun Fields.focus(field: String) {
    this[CURSOR] = field
}

/** Leaves nothing of a field behind. */
internal fun Fields.forget(field: String) {
    this[field] = ""
    setTried(field, false)
    if (this[SECRET] == field) this[SECRET] = ""
}

/** Fills a field in for somebody. */
internal fun Fields.enter(field: String, value: String) {
    forget(field)
    this[field] = value
    setTried(field)
}

/** Typing changes one character at a time. */
private fun pasted(before: String, now: String): Boolean {
    val start = before.commonPrefixWith(now).length
    return now.length - start - now.drop(start).commonSuffixWith(before.drop(start)).length > 1
}

/** Addresses are pasted with spaces and line breaks. They stay in the field and are only left out where an address is compared or saved. */
internal fun String.compact() = filterNot(Char::isWhitespace)

/**
 * A field of a page or a sheet. Whatever looks like a recovery phrase or private key is cleared before it reaches the page,
 * so it is never saved with it. The field then closes until somebody comes back to it, or the rest of a typed phrase would end up in it.
 * [problem] is shown below, or [hint] if there is none.
 */
@Composable
internal fun PageField(
    page: Fields,
    field: String,
    label: String,
    input: Input,
    problem: String?,
    optional: Boolean = false,
    placeholder: String = "",
    last: Boolean = false,
    side: (@Composable () -> Unit)? = null,
    onChange: () -> Unit = {},
    hint: @Composable () -> Unit = {},
) {
    val message = if (page[SECRET] == field) SECRET_CLEARED else problem
    val cursor = remember { FocusRequester() }
    LaunchedEffect(page[CURSOR]) {
        if (page[CURSOR] == field) {
            page[CURSOR] = ""
            cursor.requestFocus()
        }
    }
    val nowhere = remember { FocusRequester() }
    // Keys that were on their way when the field was cleared still arrive.
    var closed by remember { mutableStateOf(false) }
    Column {
        Nowhere(nowhere) { page[SECRET] == field }
        TextField(
            label, page[field],
            typing@{ typed ->
                // Compose also reports the text it already has, when the cursor comes back after such a key.
                if (closed || typed == page[field]) return@typing
                // What is cut off is gone, so everything that stays has been checked.
                val text = typed.cut(MAX_TYPED)
                val secret = inspect(text).secret
                page[SECRET] = if (secret) field else ""
                page.setTried(field, pasted(page[field], text))
                page[field] = if (secret) "" else if (input == Input.NAME) legible(text).cut(MAX_NAME) else text.replace('\n', ' ')
                if (secret) {
                    closed = true
                    nowhere.requestFocus()
                }
                onChange()
            },
            input,
            Modifier.focusRequester(cursor).onFocusChanged {
                if (it.isFocused) closed = false else if (page[field].isNotEmpty()) page.setTried(field)
            },
            optional, placeholder, message, last, side,
        )
        if (message != null) Note(message, warn = true) else hint()
    }
}

@Composable
internal fun NameField(
    page: Fields, optional: Boolean = false, placeholder: String = "", problem: String? = null, label: String = "Account name",
) = PageField(page, NAME, label, Input.NAME, problem, optional, placeholder, last = true)

internal const val NAME = "name"

/** The name somebody typed, without extra spaces. */
internal val Fields.typedName get() = this[NAME].trim().replace(Regex("\\s+"), " ")

@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun TextField(
    label: String,
    value: String,
    onValue: (String) -> Unit,
    input: Input,
    modifier: Modifier,
    optional: Boolean,
    placeholder: String,
    problem: String?,
    last: Boolean,
    side: (@Composable () -> Unit)?,
) {
    val colors = LocalPalette.current
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val focus = LocalFocusManager.current
    // Addresses and amounts are nobody's vocabulary. The keyboard must not learn, suggest or correct them.
    InterceptPlatformTextInput(
        interceptor = { request, next ->
            val private = PlatformTextInputMethodRequest { info -> request.createInputConnection(info).also { info.keepPrivate() } }
            next.startInputMethod(if (input == Input.NAME) request else private)
        },
    ) {
        BasicTextField(
            value = value,
            onValueChange = onValue,
            // In a field of several lines, the Tab key would type a tab and never leave it.
            modifier = modifier.semantics { if (problem != null) error(problem) }.onPreviewKeyEvent {
                it.key == Key.Tab && it.type == KeyEventType.KeyDown && focus.moveFocus(if (it.isShiftPressed) FocusDirection.Previous else FocusDirection.Next)
            },
            textStyle = Type.input.copy(color = colors.ink),
            interactionSource = interaction,
            cursorBrush = SolidColor(colors.action),
            singleLine = input != Input.ADDRESS,
            keyboardOptions = KeyboardOptions(
                autoCorrectEnabled = if (input == Input.NAME) null else false,
                keyboardType = when (input) {
                    Input.ADDRESS -> KeyboardType.Ascii
                    Input.AMOUNT -> KeyboardType.Decimal
                    Input.NAME -> KeyboardType.Text
                },
                imeAction = if (last) ImeAction.Done else ImeAction.Next,
            ),
        ) { text -> FieldFrame(label, optional, placeholder.takeIf { value.isEmpty() && it.isNotEmpty() }, focused, side, text) }
    }
}

private fun EditorInfo.keepPrivate() {
    imeOptions = imeOptions or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
    val text = inputType and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT
    if (text) inputType = inputType or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
}
