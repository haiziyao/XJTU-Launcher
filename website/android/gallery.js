(() => {
  const pictures = document.querySelectorAll('.screens button');
  const tabs = document.querySelectorAll('.tabs button');
  const viewer = document.querySelector('dialog');
  const preview = viewer.querySelector('img');
  const views = [
    [
      ['home.webp', '今天的日程'],
      ['week.webp', '周课表'],
    ],
    [
      ['community.jpg', '社区欢迎页'],
      ['openlife.jpg', 'OpenLife'],
    ],
  ];

  tabs.forEach((tab, index) => {
    tab.addEventListener('click', () => {
      tabs.forEach((item) => item.setAttribute('aria-pressed', String(item === tab)));
      pictures.forEach((button, i) => {
        const [file, title] = views[index][i];
        const image = button.querySelector('img');
        image.src = '../android/' + file;
        image.alt = title;
        button.setAttribute('aria-label', '放大' + title);
      });
    });
  });
  pictures.forEach((button) => {
    button.addEventListener('click', () => {
      const image = button.querySelector('img');
      preview.src = image.src;
      preview.alt = image.alt;
      viewer.showModal();
    });
  });
  viewer.addEventListener('click', () => viewer.close());
})();
