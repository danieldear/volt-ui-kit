function() {
  if (window.top !== window) return;
  document.querySelectorAll('video,audio').forEach(media => {
    media.pause();
    media.removeAttribute('src');
    media.querySelectorAll('source').forEach(source => source.remove());
    media.load();
  });
  window.stop();
}
