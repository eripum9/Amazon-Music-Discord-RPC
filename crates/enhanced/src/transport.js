// MIT License - Copyright (c) 2026 eripum9
// Run only in the selected page's default execution context.
(() => {
  if (location.href !== __EXPECTED_URL__ || document.title.trim().toLowerCase() !== __EXPECTED_TITLE__) {
    return { status: 'changed' };
  }
  const clean = value => String(value || '').replace(/\s+/g, ' ').trim();
  const text = el => clean(el && (el.innerText || el.textContent));
  const label = el => clean(el && el.getAttribute('title')) || text(el);
  const root = document.querySelector('#transportContainer.hasTrackLoaded') ||
    document.querySelector('#transportContainer') || document.querySelector('#transport');
  if (!root) return { status: 'no_match' };
  const primary = root.querySelector('.trackMetadataWrapper .primaryContainer') ||
    root.querySelector('.trackMetadata .primaryContainer') || root.querySelector('.trackMetadata .title');
  const secondary = root.querySelector('.trackMetadataWrapper .secondaryText') ||
    root.querySelector('.trackMetadata .secondaryText');
  const parts = Array.from(root.querySelectorAll(
    '.trackMetadataWrapper .secondaryInnerText, .trackMetadata .secondaryInnerText'
  )).map(text).filter(Boolean);
  const img = root.querySelector('.trackMetadataWrapper .albumArt img.artImage') ||
    root.querySelector('.albumArt img.artImage') || root.querySelector('img.artImage');
  const titleLink = primary && primary.querySelector('a');
  const track = titleLink && clean(titleLink.href).match(/\/tracks\/([A-Z0-9]{10})(?:[/?#]|$)/i);
  const button = root.querySelector('button.playPause');
  const markup = button && button.innerHTML;
  return {
    status: 'found',
    title: label(primary),
    artist: parts[0] || '',
    album: parts[1] || '',
    secondary: label(secondary),
    art_url: img && img.src,
    track_asin: track && track[1],
    position_text: text(root.querySelector('.currentPlaybackPosition')),
    remaining_text: text(root.querySelector('.currentRemainingPosition')),
    playback_status: /#pause|svg-icon--pause/i.test(markup) ? 'playing' :
      /#play|svg-icon--play/i.test(markup) ? 'paused' : ''
  };
})()
