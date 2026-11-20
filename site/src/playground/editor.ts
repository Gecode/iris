import type { ByteSpan, ColorRun, TextRange } from './protocol';
/** Native editing owns selection, undo and IME. Colours are disposable presentation. */
export function highlightEditor(textarea: HTMLTextAreaElement, overlay: HTMLElement) {
  const wrapper = textarea.parentElement;
  function clear() { wrapper?.removeAttribute('data-highlighted'); }
  const syncScroll = followScroll(textarea, overlay);
  textarea.addEventListener('input', clear);
  textarea.addEventListener('compositionstart', clear);
  return {
    clear,
    apply(source: string, runs: ColorRun[]) {
      clear();
      if (source !== textarea.value || runs.length === 0) return;
      const fragment = document.createDocumentFragment();
      let offset = 0;
      for (const run of runs) {
        if (run.start !== offset || run.end < run.start || run.end > source.length) return;
        const span = document.createElement('span');
        span.dataset.color = run.kind;
        span.textContent = source.slice(run.start, run.end);
        fragment.append(span);
        offset = run.end;
      }
      if (offset !== source.length) return;
      fragment.append(finalLine(source));
      overlay.replaceChildren(fragment);
      wrapper?.setAttribute('data-highlighted', 'true');
      syncScroll();
    },
  };
}
/**
 * Draws one error range behind the native text: an outline with a wavy
 * underline, or a bar where the range is empty. The diagnostic states the same
 * location in text, so the mark is presentation only.
 */
export function markEditor(textarea: HTMLTextAreaElement, layer: HTMLElement) {
  const viewport = layer.parentElement;
  function clear() { layer.replaceChildren(); if (viewport) viewport.hidden = true; }
  const syncScroll = followScroll(textarea, layer);
  textarea.addEventListener('input', clear);
  textarea.addEventListener('compositionstart', clear);
  return {
    clear,
    show(source: string, range: TextRange) {
      clear();
      if (source !== textarea.value || range.start > range.end || range.end > source.length) return;
      const mark = document.createElement('mark');
      mark.textContent = source.slice(range.start, range.end);
      if (range.start === range.end) mark.dataset.empty = '';
      layer.replaceChildren(source.slice(0, range.start), mark, source.slice(range.end), finalLine(source));
      if (viewport) viewport.hidden = false;
      syncScroll();
    },
  };
}
/** The range of `span`'s bytes in `text`, whose UTF-8 encoding the reader saw. */
export function utf16Range(text: string, span: ByteSpan): TextRange {
  return { start: utf16Offset(text, span.start), end: utf16Offset(text, span.end) };
}
function utf16Offset(text: string, byteOffset: number): number {
  let index = 0;
  let bytes = 0;
  while (index < text.length && bytes < byteOffset) {
    const point = text.codePointAt(index) ?? 0;
    bytes += point < 0x80 ? 1 : point < 0x800 ? 2 : point < 0x10000 ? 3 : 4;
    index += point > 0xffff ? 2 : 1;
  }
  return index;
}
/** Keeps a layer under the textarea scrolled with it; returns the sync for redraws. */
function followScroll(textarea: HTMLTextAreaElement, layer: HTMLElement) {
  function sync() {
    const viewport = layer.parentElement;
    if (viewport) { viewport.scrollTop = textarea.scrollTop; viewport.scrollLeft = textarea.scrollLeft; }
  }
  textarea.addEventListener('scroll', sync);
  return sync;
}
/** A pre otherwise drops the final empty line, unlike a native textarea. */
function finalLine(source: string): string { return source.endsWith('\n') ? '\n' : ''; }
