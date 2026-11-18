import DOMPurify from 'dompurify';
import { marked } from 'marked';

marked.use({ gfm: true, breaks: true });

/**
 * Model output is untrusted, so the Markdown is parsed first and then reduced
 * to inert HTML before it reaches `v-html`. Images are dropped: a remote image
 * in a reply would load without the user asking for it.
 */
export function renderMarkdown(text: string): string {
  const html = marked.parse(text, { async: false }) as string;
  return DOMPurify.sanitize(html, {
    FORBID_TAGS: ['style', 'form', 'input', 'textarea', 'select', 'button', 'iframe', 'img'],
    FORBID_ATTR: ['style'],
  });
}

/** Inline images the content pack may embed. Anything else stays forbidden. */
const PACK_IMAGE = /^data:image\/(png|jpeg|webp|avif|gif);base64,[a-z0-9+/=]+$/i;

/**
 * Community article bodies may carry inline images, but only as embedded data
 * URIs produced by the build script. A remote image would load without the user
 * asking for it, so any other `src` is stripped and the element removed.
 */
export function renderCommunityMarkdown(text: string): string {
  const clean = DOMPurify.sanitize(marked.parse(text, { async: false }) as string, {
    FORBID_TAGS: ['style', 'form', 'input', 'textarea', 'select', 'button', 'iframe'],
    FORBID_ATTR: ['style'],
  });
  // Parse the already-clean HTML to judge each image's `src` as an attribute
  // value rather than as text, so `srcset`/quoting tricks cannot slip past.
  const doc = new DOMParser().parseFromString(clean, 'text/html');
  for (const image of Array.from(doc.querySelectorAll('img'))) {
    const src = image.getAttribute('src') ?? '';
    if (!PACK_IMAGE.test(src)) {
      image.remove();
      continue;
    }
    for (const attribute of Array.from(image.attributes)) {
      if (attribute.name !== 'src' && attribute.name !== 'alt' && attribute.name !== 'title') {
        image.removeAttribute(attribute.name);
      }
    }
    image.setAttribute('loading', 'lazy');
    image.setAttribute('decoding', 'async');
  }
  return doc.body.innerHTML;
}
