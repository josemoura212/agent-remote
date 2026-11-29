export function nearBottom(slack = 160) {
  return window.innerHeight + window.scrollY >= document.body.scrollHeight - slack;
}

export function scrollToEnd() {
  window.scrollTo(0, document.body.scrollHeight);
}
