const zoneLabel = document.querySelector('.agenda-zone');
const zone = zoneLabel.querySelector('select');
const heading = document.querySelector('#agenda-heading');
const times = [...document.querySelectorAll('.agenda-hours time')];

zone.addEventListener('change', update);
zoneLabel.hidden = false;

function update() {
  const timeZone = zone.value;
  const hours = new Intl.DateTimeFormat('zh-CN', { timeZone, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
  const date = new Intl.DateTimeFormat('zh-CN', { timeZone, dateStyle: 'full' });
  for (const time of times) time.textContent = hours.format(new Date(time.dateTime));
  heading.textContent = date.format(new Date(times[0].dateTime));
}
