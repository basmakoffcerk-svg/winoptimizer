const { invoke } = window.__TAURI__.core;

// Состояние приложения
let currentTab = 'dashboard';
let systemStatsInterval;
let foundFiles = [];
let foundRegistryIssues = [];

// Переменные для расчета здоровья системы в реальном времени
let lastCpuUsage = 0;
let lastRamUsage = 0;
let fileIssuesCount = 0;
let regIssuesCount = 0;

// DOM Элементы
let tabButtons;
let tabContents;
let sbOsName, sbCpuName;
let valCpu, valRam, valDisk;
let barCpu, barRam, barDisk;
let statusPercent, statusProgress, statusTitle, statusDesc;

// Инициализация
window.addEventListener('DOMContentLoaded', () => {
  initUI();
  initWindowControls();
  initTabNavigation();
  initResourceMonitoring();
  initCleanerLogic();
  initRegistryLogic();
  initTweaksLogic();
  initUninstallerLogic();
  initTreemapLogic();
  initInstallerLogic();
  initContextMenuLogic();
  
  // Вызовем разово для мгновенного отображения данных
  updateSystemStats();
});

// Настройка элементов интерфейса
function initUI() {
  tabButtons = document.querySelectorAll('.nav-item');
  tabContents = document.querySelectorAll('.tab-content');
  sbOsName = document.getElementById('sb-os-name');
  sbCpuName = document.getElementById('sb-cpu-name');
  valCpu = document.getElementById('val-cpu');
  valRam = document.getElementById('val-ram');
  valDisk = document.getElementById('val-disk');
  barCpu = document.getElementById('bar-cpu');
  barRam = document.getElementById('bar-ram');
  barDisk = document.getElementById('bar-disk');
  statusPercent = document.getElementById('status-percent');
  statusProgress = document.getElementById('status-progress');
  statusTitle = document.getElementById('status-title');
  statusDesc = document.getElementById('status-desc');
  
  // Кнопка модалки OK
  document.getElementById('btn-modal-ok').addEventListener('click', hideModal);
}

// Управление окном
function initWindowControls() {
  document.getElementById('btn-close').addEventListener('click', () => {
    invoke('close_window');
  });
  document.getElementById('btn-minimize').addEventListener('click', () => {
    invoke('minimize_window');
  });
}

// Навигация по вкладкам
function initTabNavigation() {
  tabButtons.forEach(button => {
    button.addEventListener('click', () => {
      const targetTab = button.getAttribute('data-tab');
      
      // Снимаем класс active со всех кнопок и вкладок
      tabButtons.forEach(btn => btn.classList.remove('active'));
      tabContents.forEach(tab => tab.classList.remove('active'));
      
      // Добавляем активный класс
      button.classList.add('active');
      const targetContent = document.getElementById(`tab-${targetTab}`);
      if (targetContent) {
        targetContent.classList.add('active');
      }
      
      currentTab = targetTab;
    });
  });
}

// Мониторинг системных ресурсов
function initResourceMonitoring() {
  // Раз в 1.5 секунды запрашиваем информацию о ресурсах
  updateSystemStats();
  systemStatsInterval = setInterval(updateSystemStats, 1500);
  
  // Кнопка быстрого сканирования на Дашборде переключает на вкладку очистки диска
  document.getElementById('btn-quick-scan').addEventListener('click', () => {
    const cleanTabBtn = document.querySelector('[data-tab="cleaner"]');
    if (cleanTabBtn) cleanTabBtn.click();
    
    // И сразу запускаем сканирование файлов
    setTimeout(() => {
      document.getElementById('btn-scan-files').click();
    }, 100);
  });

  // Кнопка сброса памяти RAM
  const btnBoostRam = document.getElementById('btn-boost-ram');
  if (btnBoostRam) {
    btnBoostRam.addEventListener('click', async () => {
      const originalText = btnBoostRam.textContent;
      btnBoostRam.textContent = "Очистка...";
      btnBoostRam.disabled = true;
      btnBoostRam.style.opacity = '0.7';
      
      try {
        const freedBytes = await invoke('boost_ram');
        showModal("Память очищена", `Интеллектуальный бустер освободил: ${formatBytes(freedBytes)}`, "⚡");
        updateSystemStats();
      } catch (err) {
        console.error(err);
        showModal("Ошибка бустера ОЗУ", `Не удалось очистить оперативную память: ${err}`, "❌");
      } finally {
        btnBoostRam.textContent = originalText;
        btnBoostRam.disabled = false;
        btnBoostRam.style.opacity = '1';
      }
    });
  }
}

async function updateSystemStats() {
  try {
    const stats = await invoke('get_system_stats');
    
    // Сайдбар
    sbOsName.textContent = stats.os_name;
    sbCpuName.textContent = stats.cpu_name;
    
    // Значения
    valCpu.textContent = `${Math.round(stats.cpu_usage)}%`;
    valRam.textContent = `${Math.round(stats.ram_usage_percent)}% (${(stats.ram_used_mb / 1024).toFixed(1)} / ${(stats.ram_total_mb / 1024).toFixed(1)} ГБ)`;
    valDisk.textContent = `${Math.round(stats.disk_usage_percent)}% (Свободно: ${stats.disk_free_gb} из ${stats.disk_total_gb} ГБ)`;
    
    // Прогресс-бары
    barCpu.style.width = `${stats.cpu_usage}%`;
    barRam.style.width = `${stats.ram_usage_percent}%`;
    barDisk.style.width = `${stats.disk_usage_percent}%`;
    
    // Сохраняем для расчета здоровья
    lastCpuUsage = stats.cpu_usage;
    lastRamUsage = stats.ram_usage_percent;
    
    updateHealthIndicator();
  } catch (err) {
    console.error("Ошибка при получении системной информации:", err);
  }
}

// Расчет и обновление индикатора здоровья системы
function updateHealthIndicator() {
  // Здоровье системы складывается из загрузки процессора, ОЗУ,
  // а также наличия мусора и проблем в реестре.
  let health = 100;
  
  // Штраф за загрузку процессора (до -25%)
  if (lastCpuUsage > 30) {
    health -= Math.min(25, (lastCpuUsage - 30) * 0.4);
  }
  
  // Штраф за занятую память (до -20%)
  if (lastRamUsage > 60) {
    health -= Math.min(20, (lastRamUsage - 60) * 0.5);
  }
  
  // Штраф за мусор (до -15%)
  if (fileIssuesCount > 0) {
    health -= 15;
  }
  
  // Штраф за реестр (до -15%)
  if (regIssuesCount > 0) {
    health -= 15;
  }
  
  health = Math.max(15, Math.round(health)); // здоровье не может быть меньше 15%
  
  statusPercent.textContent = `${health}%`;
  
  // Обновляем SVG круговую диаграмму (длина окружности 100)
  statusProgress.setAttribute('stroke-dasharray', `${health}, 100`);
  
  // Цвета круга здоровья
  if (health > 80) {
    statusProgress.style.stroke = "var(--green)";
    statusProgress.style.filter = "drop-shadow(0 0 6px rgba(16, 185, 129, 0.35))";
    statusTitle.textContent = "Система в отличном состоянии";
    statusDesc.textContent = "Выполнен базовый тюнинг, ресурсы распределены оптимально. Продолжайте в том же духе!";
  } else if (health > 50) {
    statusProgress.style.stroke = "var(--primary)";
    statusProgress.style.filter = "drop-shadow(0 0 6px var(--primary-glow))";
    statusTitle.textContent = "Требуется оптимизация";
    statusDesc.textContent = "Обнаружены временные файлы и возможные проблемы в реестре. Запустите очистку для освобождения места.";
  } else {
    statusProgress.style.stroke = "var(--red)";
    statusProgress.style.filter = "drop-shadow(0 0 6px rgba(244, 63, 94, 0.35))";
    statusTitle.textContent = "Критическое состояние!";
    statusDesc.textContent = "Высокая фоновая нагрузка или скопление системного мусора. Рекомендуется немедленная очистка диска и реестра.";
  }
}

// Логика вкладки "Очистка диска"
function initCleanerLogic() {
  const btnScan = document.getElementById('btn-scan-files');
  const btnClean = document.getElementById('btn-clean-files');
  const placeholder = document.getElementById('clean-results-placeholder');
  const resultsData = document.getElementById('clean-results-data');
  const loader = document.getElementById('clean-loader');
  const fileListBody = document.getElementById('file-list-body');
  const chkSelectAll = document.getElementById('chk-select-all-files');
  
  // Кнопка "Анализировать"
  btnScan.addEventListener('click', async () => {
    // Получаем выбранные категории
    const categories = [];
    if (document.getElementById('chk-clean-temp').checked) categories.push('temp');
    if (document.getElementById('chk-clean-log').checked) categories.push('log');
    if (document.getElementById('chk-clean-cache').checked) categories.push('cache');
    const includeBrowserOpt = document.getElementById('chk-clean-browser-opt').checked;
    
    if (categories.length === 0 && !includeBrowserOpt) {
      showModal("Внимание", "Пожалуйста, выберите хотя бы одну категорию для сканирования.", "⚠️");
      return;
    }
    
    // Показываем лоадер
    placeholder.classList.add('hidden');
    resultsData.classList.add('hidden');
    btnClean.classList.add('hidden');
    loader.classList.remove('hidden');
    
    try {
      let scanRes = { items: [], total_size_bytes: 0 };
      if (categories.length > 0) {
        scanRes = await invoke('scan_files', { categories });
      }
      foundFiles = scanRes.items;
      let totalSizeBytes = scanRes.total_size_bytes;
      
      if (includeBrowserOpt) {
        foundFiles.push({
          path: 'browser_databases_optimization',
          name: 'Сжатие баз данных Chrome и Edge (VACUUM)',
          size_bytes: 104857600, // 100 МБ для оценки в UI
          category: 'browser_opt'
        });
        totalSizeBytes += 104857600;
      }
      
      // Скрываем лоадер
      loader.classList.add('hidden');
      
      if (foundFiles.length === 0) {
        placeholder.classList.remove('hidden');
        placeholder.querySelector('p').textContent = "Временные файлы не найдены. Ваша система чиста!";
        fileIssuesCount = 0;
        return;
      }
      
      fileIssuesCount = foundFiles.length;
      
      // Заполняем таблицу
      fileListBody.innerHTML = '';
      foundFiles.forEach(file => {
        const tr = document.createElement('tr');
        tr.innerHTML = `
          <td><input type="checkbox" class="file-chk" data-path="${file.path}" checked></td>
          <td>
            <div class="file-name-cell">
              <span class="file-name-title">${file.name}</span>
              <span class="file-path-col">${file.path}</span>
            </div>
          </td>
          <td><span class="badge badge-${file.category}">${getCategoryName(file.category)}</span></td>
          <td style="text-align: right; font-weight: 600;">${file.path === 'browser_databases_optimization' ? 'Оценка: ~100 МБ' : formatBytes(file.size_bytes)}</td>
        `;
        fileListBody.appendChild(tr);
      });
      
      // Обновляем сводку
      document.getElementById('clean-files-count').textContent = foundFiles.length;
      document.getElementById('clean-files-size').textContent = formatBytes(totalSizeBytes);
      
      resultsData.classList.remove('hidden');
      btnClean.classList.remove('hidden');
      
      // Сбрасываем главный чекбокс в checked
      chkSelectAll.checked = true;
    } catch (err) {
      console.error(err);
      loader.classList.add('hidden');
      placeholder.classList.remove('hidden');
      showModal("Ошибка", `Не удалось просканировать диск: ${err}`, "❌");
    }
  });
  
  // Выбор всех файлов
  chkSelectAll.addEventListener('change', (e) => {
    const chks = fileListBody.querySelectorAll('.file-chk');
    chks.forEach(chk => chk.checked = e.target.checked);
  });
  
  // Кнопка "Очистить"
  btnClean.addEventListener('click', async () => {
    const checkedBoxes = fileListBody.querySelectorAll('.file-chk:checked');
    const pathsToDelete = Array.from(checkedBoxes).map(chk => chk.getAttribute('data-path'));
    
    if (pathsToDelete.length === 0) {
      showModal("Внимание", "Пожалуйста, выберите файлы для удаления.", "⚠️");
      return;
    }
    
    const cleanBrowserOptSelected = pathsToDelete.includes('browser_databases_optimization');
    const filteredPathsToDelete = pathsToDelete.filter(path => path !== 'browser_databases_optimization');
    
    // Блокируем UI лоадером
    resultsData.classList.add('hidden');
    btnClean.classList.add('hidden');
    loader.classList.remove('hidden');
    document.getElementById('clean-loader-text').textContent = "Очистка и сжатие баз данных...";
    
    try {
      let browserFreedBytes = 0;
      if (cleanBrowserOptSelected) {
        try {
          browserFreedBytes = await invoke('optimize_browsers');
        } catch (e) {
          console.error("Ошибка сжатия баз данных браузера:", e);
        }
      }
      
      let deletedBytes = 0;
      if (filteredPathsToDelete.length > 0) {
        deletedBytes = await invoke('delete_files', { paths: filteredPathsToDelete });
      }
      
      const totalFreed = deletedBytes + browserFreedBytes;
      
      loader.classList.add('hidden');
      placeholder.classList.remove('hidden');
      placeholder.querySelector('p').textContent = "Очистка завершена. Диск и базы данных оптимизированы!";
      
      // Сбрасываем найденное
      fileIssuesCount = 0;
      foundFiles = [];
      
      showModal("Очистка завершена", `Успешно удалено файлов и оптимизировано БД. Освобождено места: ${formatBytes(totalFreed)}`, "✅");
      updateSystemStats();
    } catch (err) {
      console.error(err);
      loader.classList.add('hidden');
      placeholder.classList.remove('hidden');
      showModal("Ошибка", `Не удалось удалить файлы: ${err}`, "❌");
    }
  });
}

// Логика вкладки "Очистка реестра"
function initRegistryLogic() {
  const btnScan = document.getElementById('btn-scan-reg');
  const btnFix = document.getElementById('btn-fix-reg');
  const placeholder = document.getElementById('reg-results-placeholder');
  const resultsData = document.getElementById('reg-results-data');
  const loader = document.getElementById('reg-loader');
  const regListBody = document.getElementById('reg-list-body');
  const chkSelectAll = document.getElementById('chk-select-all-reg');

  // Кнопка "Сканировать реестр"
  btnScan.addEventListener('click', async () => {
    placeholder.classList.add('hidden');
    resultsData.classList.add('hidden');
    btnFix.classList.add('hidden');
    loader.classList.remove('hidden');
    
    try {
      const issues = await invoke('scan_registry_issues');
      foundRegistryIssues = issues;
      
      loader.classList.add('hidden');
      
      if (foundRegistryIssues.length === 0) {
        placeholder.classList.remove('hidden');
        placeholder.querySelector('p').textContent = "Проблем в реестре не обнаружено!";
        regIssuesCount = 0;
        return;
      }
      
      regIssuesCount = foundRegistryIssues.length;
      
      // Заполняем таблицу
      regListBody.innerHTML = '';
      foundRegistryIssues.forEach(issue => {
        const tr = document.createElement('tr');
        tr.innerHTML = `
          <td><input type="checkbox" class="reg-chk" data-id="${issue.id}" checked></td>
          <td>
            <div class="file-name-cell">
              <span class="file-name-title">${issue.value_name || 'Ключ по умолчанию'}</span>
              <span class="file-path-col">${issue.key_path}</span>
              <span class="file-path-col" style="color: #ec4899;">${issue.description}</span>
            </div>
          </td>
          <td><span class="badge badge-reg-err">${getIssueTypeName(issue.issue_type)}</span></td>
        `;
        regListBody.appendChild(tr);
      });
      
      document.getElementById('reg-issues-count').textContent = foundRegistryIssues.length;
      resultsData.classList.remove('hidden');
      btnFix.classList.remove('hidden');
      
      chkSelectAll.checked = true;
    } catch (err) {
      console.error(err);
      loader.classList.add('hidden');
      placeholder.classList.remove('hidden');
      showModal("Ошибка", `Не удалось просканировать реестр: ${err}`, "❌");
    }
  });

  // Выбор всех ошибок реестра
  chkSelectAll.addEventListener('change', (e) => {
    const chks = regListBody.querySelectorAll('.reg-chk');
    chks.forEach(chk => chk.checked = e.target.checked);
  });

  // Кнопка "Исправить"
  btnFix.addEventListener('click', async () => {
    const checkedBoxes = regListBody.querySelectorAll('.reg-chk:checked');
    const selectedIds = Array.from(checkedBoxes).map(chk => chk.getAttribute('data-id'));
    
    if (selectedIds.length === 0) {
      showModal("Внимание", "Пожалуйста, выберите проблемы для исправления.", "⚠️");
      return;
    }
    
    const issuesToFix = foundRegistryIssues.filter(issue => selectedIds.includes(issue.id));
    
    resultsData.classList.add('hidden');
    btnFix.classList.add('hidden');
    loader.classList.remove('hidden');
    document.getElementById('reg-loader-text').textContent = "Резервное копирование и исправление реестра...";

    try {
      // backup_dir передаем пустым, Rust-бэкенд сам сохранит во временную директорию
      const fixedCount = await invoke('fix_registry_issues', { issues: issuesToFix, backupDir: "" });
      
      loader.classList.add('hidden');
      placeholder.classList.remove('hidden');
      placeholder.querySelector('p').textContent = "Исправление реестра завершено!";
      
      regIssuesCount = 0;
      foundRegistryIssues = [];
      
      showModal("Реестр оптимизирован", `Успешно устранено ${fixedCount} ошибок реестра. Резервная копия реестра была сохранена во временную папку.`, "✅");
      updateSystemStats();
    } catch (err) {
      console.error(err);
      loader.classList.add('hidden');
      placeholder.classList.remove('hidden');
      showModal("Ошибка", `Не удалось исправить реестр: ${err}`, "❌");
    }
  });
}

// Логика вкладки "Оптимизация" (Твики)
async function initTweaksLogic() {
  const container = document.getElementById('tweaks-container');
  
  try {
    const tweaks = await invoke('get_tweaks');
    container.innerHTML = '';
    
    tweaks.forEach(tweak => {
      const card = document.createElement('div');
      card.className = 'card tweak-card';
      card.innerHTML = `
        <div class="tweak-info">
          <span class="tweak-title">${tweak.name}</span>
          <span class="tweak-desc">${tweak.description}</span>
        </div>
        <label class="switch">
          <input type="checkbox" class="tweak-toggle" data-id="${tweak.id}" ${tweak.is_applied ? 'checked' : ''}>
          <span class="slider"></span>
        </label>
      `;
      container.appendChild(card);
    });
    
    // Вешаем обработчики на переключатели
    const toggles = container.querySelectorAll('.tweak-toggle');
    toggles.forEach(toggle => {
      toggle.addEventListener('change', async (e) => {
        const id = toggle.getAttribute('data-id');
        const enable = e.target.checked;
        
        try {
          await invoke('apply_tweak', { id, enable });
        } catch (err) {
          console.error(err);
          e.target.checked = !enable; // Откатываем переключатель при ошибке
          showModal("Ошибка твика", `Не удалось применить настройку: ${err}`, "❌");
        }
      });
    });
    
  } catch (err) {
    console.error(err);
    container.innerHTML = `<p style="color: var(--red); padding: 20px;">Ошибка при загрузке твиков: ${err}</p>`;
  }
}

// Помощники-хелперы
function getCategoryName(cat) {
  switch (cat) {
    case 'temp': return 'Временный файл';
    case 'log': return 'Системный лог';
    case 'cache': return 'Кэш браузера';
    case 'browser_opt': return 'Браузер (SQLite)';
    default: return cat;
  }
}

function getIssueTypeName(type) {
  switch (type) {
    case 'missing_file': return 'Файл отсутствует';
    case 'obsolete_software': return 'Устаревшая запись';
    case 'invalid_association': return 'Битый ассоциатор';
    default: return 'Ошибка реестра';
  }
}

function formatBytes(bytes, decimals = 2) {
  if (bytes === 0) return '0 Байт';
  const k = 1024;
  const dm = decimals < 0 ? 0 : decimals;
  const sizes = ['Байт', 'КБ', 'МБ', 'ГБ', 'ТБ'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(dm)) + ' ' + sizes[i];
}

// Модальное окно уведомлений
function showModal(title, description, icon = '✅') {
  document.getElementById('modal-title').textContent = title;
  document.getElementById('modal-desc').textContent = description;
  document.querySelector('.modal-icon').textContent = icon;
  
  // Установка иконочных цветов
  const iconEl = document.querySelector('.modal-icon');
  if (icon === '❌') {
    iconEl.style.color = 'var(--red)';
    iconEl.style.filter = 'drop-shadow(0 0 10px rgba(244, 63, 94, 0.2))';
  } else if (icon === '⚠️') {
    iconEl.style.color = '#f59e0b';
    iconEl.style.filter = 'drop-shadow(0 0 10px rgba(245, 158, 11, 0.2))';
  } else {
    iconEl.style.color = 'var(--green)';
    iconEl.style.filter = 'drop-shadow(0 0 10px rgba(16, 185, 129, 0.2))';
  }
  
  document.getElementById('alert-modal').classList.remove('hidden');
}

function hideModal() {
  document.getElementById('alert-modal').classList.add('hidden');
}

// Переменные деинсталлятора
let installedApps = [];
let foundLeftovers = [];

function initUninstallerLogic() {
  const btnRefresh = document.getElementById('btn-refresh-apps');
  const searchInput = document.getElementById('search-apps');
  const chkSelectAllLeftovers = document.getElementById('chk-select-all-leftovers');
  const btnCleanLeftovers = document.getElementById('btn-clean-leftovers');
  const btnSkipLeftovers = document.getElementById('btn-skip-leftovers');

  // Кнопка обновления
  btnRefresh.addEventListener('click', loadInstalledApps);

  // Фильтр поиска
  searchInput.addEventListener('input', () => {
    const query = searchInput.value.toLowerCase().trim();
    const filtered = installedApps.filter(app => 
      app.name.toLowerCase().includes(query) || 
      app.publisher.toLowerCase().includes(query)
    );
    renderApps(filtered);
  });

  // Чекбокс выбора всех остатков
  chkSelectAllLeftovers.addEventListener('change', (e) => {
    const chks = document.querySelectorAll('.leftover-chk');
    chks.forEach(chk => chk.checked = e.target.checked);
  });

  // Удаление остатков
  btnCleanLeftovers.addEventListener('click', async () => {
    const checkedBoxes = document.querySelectorAll('.leftover-chk:checked');
    const selectedPaths = Array.from(checkedBoxes).map(chk => chk.getAttribute('data-path'));

    if (selectedPaths.length === 0) {
      showModal("Внимание", "Пожалуйста, выберите хотя бы один элемент для удаления.", "⚠️");
      return;
    }

    const itemsToClean = foundLeftovers.filter(item => selectedPaths.includes(item.path));
    
    // Скрываем модалку остатков
    document.getElementById('leftovers-modal').classList.add('hidden');
    
    // Показываем лоадер во вкладке
    document.getElementById('apps-data').classList.add('hidden');
    document.getElementById('apps-loader').classList.remove('hidden');
    document.querySelector('#apps-loader p').textContent = "Очистка остаточных файлов и записей реестра...";

    try {
      const cleanedCount = await invoke('clean_app_leftovers', { items: itemsToClean });
      showModal("Очистка завершена", `Успешно удалено ${cleanedCount} остаточных файлов/ключей реестра. Система полностью очищена от следов приложения!`, "✅");
    } catch (err) {
      console.error(err);
      showModal("Ошибка очистки", `Не удалось полностью удалить остатки: ${err}`, "❌");
    } finally {
      // Перезагружаем список
      loadInstalledApps();
    }
  });

  // Закрытие модалки без очистки остатков
  btnSkipLeftovers.addEventListener('click', () => {
    document.getElementById('leftovers-modal').classList.add('hidden');
    loadInstalledApps();
  });

  // Начальная загрузка при переключении на вкладку
  document.querySelector('[data-tab="uninstaller"]').addEventListener('click', () => {
    if (installedApps.length === 0) {
      loadInstalledApps();
    }
  });
}

async function loadInstalledApps() {
  const loader = document.getElementById('apps-loader');
  const dataBox = document.getElementById('apps-data');

  loader.classList.remove('hidden');
  dataBox.classList.add('hidden');
  document.querySelector('#apps-loader p').textContent = "Получение списка установленных программ...";

  try {
    installedApps = await invoke('get_installed_apps');
    document.getElementById('apps-count').textContent = installedApps.length;
    renderApps(installedApps);
  } catch (err) {
    console.error(err);
    document.getElementById('apps-list-body').innerHTML = `<tr><td colspan="4" style="color: var(--red); text-align: center;">Не удалось загрузить список программ: ${err}</td></tr>`;
  } finally {
    loader.classList.add('hidden');
    dataBox.classList.remove('hidden');
  }
}

function renderApps(apps) {
  const body = document.getElementById('apps-list-body');
  body.innerHTML = '';

  if (apps.length === 0) {
    body.innerHTML = `<tr><td colspan="4" style="text-align: center; color: var(--text-muted);">Программы не найдены</td></tr>`;
    return;
  }

  apps.forEach(app => {
    const tr = document.createElement('tr');
    tr.innerHTML = `
      <td>
        <div class="file-name-cell">
          <span class="file-name-title">${app.name}</span>
          <span class="file-path-col">${app.install_location || 'Путь установки неизвестен'}</span>
        </div>
      </td>
      <td>${app.publisher || 'Неизвестно'}</td>
      <td>${app.version || '—'}</td>
      <td style="text-align: right;">
        <button class="btn btn-danger btn-uninstall" data-id="${app.id}">Удалить</button>
      </td>
    `;

    // Привязываем событие удаления к кнопке
    tr.querySelector('.btn-uninstall').addEventListener('click', () => {
      startUninstallProcess(app);
    });

    body.appendChild(tr);
  });
}

async function startUninstallProcess(app) {
  const loader = document.getElementById('apps-loader');
  const dataBox = document.getElementById('apps-data');

  // Показываем лоадер с информацией о процессе удаления
  dataBox.classList.add('hidden');
  loader.classList.remove('hidden');
  document.querySelector('#apps-loader p').textContent = `Выполняется деинсталляция ${app.name}... Пожалуйста, следуйте инструкциям деинсталлятора на экране.`;

  try {
    // 1. Запуск деинсталлятора
    await invoke('uninstall_app', { uninstallString: app.uninstall_string });

    // 2. Сканирование остатков
    document.querySelector('#apps-loader p').textContent = `Поиск оставшихся следов (файлов, папок и ключей реестра) для ${app.name}...`;
    foundLeftovers = await invoke('scan_app_leftovers', { app });

    loader.classList.add('hidden');
    dataBox.classList.remove('hidden');

    if (foundLeftovers.length === 0) {
      showModal("Удаление завершено", `Программа ${app.name} успешно удалена. Следов приложения в системе не обнаружено!`, "✅");
      loadInstalledApps();
    } else {
      // Показываем модалку с остатками
      const leftoversBody = document.getElementById('leftovers-list-body');
      leftoversBody.innerHTML = '';

      foundLeftovers.forEach(item => {
        const tr = document.createElement('tr');
        tr.innerHTML = `
          <td><input type="checkbox" class="leftover-chk" data-path="${item.path}" checked></td>
          <td style="font-size: 0.85rem; word-break: break-all;">${item.path}</td>
          <td><span class="badge badge-${getLeftoverBadgeClass(item.leftover_type)}">${getLeftoverTypeNameRU(item.leftover_type)}</span></td>
          <td style="text-align: right; font-weight: 600;">${item.size_bytes > 0 ? formatBytes(item.size_bytes) : '—'}</td>
        `;
        leftoversBody.appendChild(tr);
      });

      // Сбрасываем чекбокс выбора всех
      document.getElementById('chk-select-all-leftovers').checked = true;

      // Открываем модалку
      document.getElementById('leftovers-modal').classList.remove('hidden');
    }
  } catch (err) {
    console.error(err);
    loader.classList.add('hidden');
    dataBox.classList.remove('hidden');
    showModal("Ошибка удаления", `Не удалось завершить удаление программы: ${err}`, "❌");
  }
}

function getLeftoverBadgeClass(type) {
  switch (type) {
    case 'File': return 'file';
    case 'Directory': return 'dir';
    case 'RegistryKey': return 'reg';
    default: return 'temp';
  }
}

function getLeftoverTypeNameRU(type) {
  switch (type) {
    case 'File': return 'Файл';
    case 'Directory': return 'Папка';
    case 'RegistryKey': return 'Реестр';
    default: return type;
  }
}

// Переменные Treemap
let treemapFiles = [];
let treemapRects = [];
let hoveredRect = null;
let selectedRect = null;
let scanPath = '';

function initTreemapLogic() {
  const btnScan = document.getElementById('btn-scan-treemap');
  const pathInput = document.getElementById('scan-path-input');
  const canvas = document.getElementById('treemap-canvas');
  const btnDeleteFile = document.getElementById('btn-delete-treemap-file');
  
  // Установим путь по умолчанию в зависимости от ОС
  if (navigator.userAgent.includes('Mac') || !navigator.userAgent.includes('Windows')) {
    pathInput.value = '/tmp';
  } else {
    pathInput.value = 'C:\\Windows\\Temp';
  }

  // Клик по кнопке "Анализировать"
  btnScan.addEventListener('click', async () => {
    const rootPath = pathInput.value.trim();
    if (!rootPath) {
      showModal("Внимание", "Пожалуйста, введите путь для сканирования.", "⚠️");
      return;
    }

    scanPath = rootPath;
    const loader = document.getElementById('treemap-loader');
    const dataBox = document.getElementById('treemap-data');

    loader.classList.remove('hidden');
    dataBox.classList.add('hidden');
    btnDeleteFile.classList.add('hidden');
    hoveredRect = null;
    selectedRect = null;

    try {
      treemapFiles = await invoke('get_disk_tree', { rootPath });
      loader.classList.add('hidden');
      
      if (treemapFiles.length === 0) {
        showModal("Анализ завершен", "В выбранной директории нет файлов.", "⚠️");
        return;
      }

      dataBox.classList.remove('hidden');
      
      // Инициализируем отрисовку Treemap
      buildTreemap();
    } catch (err) {
      console.error(err);
      loader.classList.add('hidden');
      showModal("Ошибка сканирования", `Не удалось просканировать директорию: ${err}`, "❌");
    }
  });

  // Отслеживание мыши над Canvas
  canvas.addEventListener('mousemove', (e) => {
    if (treemapRects.length === 0) return;
    
    const rect = canvas.getBoundingClientRect();
    // Рассчитываем координаты с учетом масштаба Canvas
    const mouseX = (e.clientX - rect.left) * (canvas.width / rect.width);
    const mouseY = (e.clientY - rect.top) * (canvas.height / rect.height);

    let found = null;
    for (const r of treemapRects) {
      if (mouseX >= r.x && mouseX <= r.x + r.w && mouseY >= r.y && mouseY <= r.y + r.h) {
        found = r;
        break;
      }
    }

    if (found !== hoveredRect) {
      hoveredRect = found;
      drawTreemapCanvas();
      if (hoveredRect) {
        updateTreemapFileInfo(hoveredRect.file);
      }
    }
  });

  // Клик по Canvas для выбора файла
  canvas.addEventListener('click', () => {
    if (hoveredRect) {
      selectedRect = hoveredRect;
      drawTreemapCanvas();
      btnDeleteFile.classList.remove('hidden');
      updateTreemapFileInfo(selectedRect.file);
    }
  });

  // Удаление выбранного файла
  btnDeleteFile.addEventListener('click', async () => {
    if (!selectedRect) return;
    
    const file = selectedRect.file;
    
    // Скрываем кнопку удаления перед процессом
    btnDeleteFile.classList.add('hidden');

    try {
      // Удаляем через бэкенд
      const paths = [file.path];
      await invoke('delete_files', { paths });
      
      showModal("Файл удален", `Файл ${file.name} успешно удален!`, "✅");
      
      // Перезапускаем сканирование
      btnScan.click();
    } catch (err) {
      console.error(err);
      showModal("Ошибка удаления", `Не удалось удалить файл: ${err}`, "❌");
      btnDeleteFile.classList.remove('hidden');
    }
  });
}

function updateTreemapFileInfo(file) {
  const infoDiv = document.getElementById('treemap-file-info');
  infoDiv.innerHTML = `
    <div class="detail-item">
      <div class="detail-label">Имя файла</div>
      <div class="detail-val" style="font-weight: 700;">${file.name}</div>
    </div>
    <div class="detail-item">
      <div class="detail-label">Размер</div>
      <div class="detail-val" style="color: var(--cyan); font-weight: 700;">${formatBytes(file.size_bytes)}</div>
    </div>
    <div class="detail-item">
      <div class="detail-label">Тип файла</div>
      <div class="detail-val"><span class="badge" style="background: rgba(255,255,255,0.05); color: #fff;">${file.extension.toUpperCase() || 'Без расширения'}</span></div>
    </div>
    <div class="detail-item">
      <div class="detail-label">Полный путь</div>
      <div class="detail-val-small" style="font-size: 0.8rem; color: var(--text-muted); word-break: break-all; margin-top: 4px;">${file.path}</div>
    </div>
  `;
}

function buildTreemap() {
  const canvas = document.getElementById('treemap-canvas');
  treemapRects = [];
  hoveredRect = null;
  selectedRect = null;

  if (treemapFiles.length === 0) return;

  // Запуск бинарного разделения (Slice-and-Dice)
  divideRect(0, 0, canvas.width, canvas.height, treemapFiles);

  drawTreemapCanvas();
}

// Рекурсивный алгоритм деления прямоугольника
function divideRect(x, y, w, h, files) {
  if (files.length === 0) return;

  if (files.length === 1) {
    treemapRects.push({ x, y, w, h, file: files[0] });
    return;
  }

  // Считаем общий размер файлов
  const totalSize = files.reduce((sum, f) => sum + f.size_bytes, 0);
  if (totalSize === 0) return;

  // Разделяем файлы на две группы примерно равного размера
  let halfSize = totalSize / 2;
  let currentSum = 0;
  let splitIndex = 0;

  for (let i = 0; i < files.length; i++) {
    currentSum += files[i].size_bytes;
    if (currentSum >= halfSize) {
      splitIndex = i + 1;
      break;
    }
  }

  // Защита от выхода за границы
  if (splitIndex === 0) splitIndex = 1;
  if (splitIndex >= files.length) splitIndex = files.length - 1;

  const group1 = files.slice(0, splitIndex);
  const group2 = files.slice(splitIndex);

  const group1Size = group1.reduce((sum, f) => sum + f.size_bytes, 0);
  const ratio = group1Size / totalSize;

  // Выбираем ось разреза
  if (w > h) {
    // Вертикальный разрез (по ширине)
    const w1 = w * ratio;
    divideRect(x, y, w1, h, group1);
    divideRect(x + w1, y, w - w1, h, group2);
  } else {
    // Горизонтальный разрез (по высоте)
    const h1 = h * ratio;
    divideRect(x, y, w, h1, group1);
    divideRect(x, y + h1, w, h - h1, group2);
  }
}

function drawTreemapCanvas() {
  const canvas = document.getElementById('treemap-canvas');
  const ctx = canvas.getContext('2d');

  // Очистка Canvas
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  // Рисуем каждый файл
  treemapRects.forEach(r => {
    ctx.fillStyle = getFileColor(r.file.extension);
    ctx.fillRect(r.x, r.y, r.w, r.h);

    // Внутренняя тонкая граница
    ctx.strokeStyle = 'rgba(10, 13, 24, 0.4)';
    ctx.lineWidth = 1;
    ctx.strokeRect(r.x, r.y, r.w, r.h);

    // Рисуем текст (имя файла), если блок достаточно большой
    if (r.w > 45 && r.h > 20) {
      ctx.fillStyle = 'rgba(255, 255, 255, 0.9)';
      ctx.font = 'bold 9px Segoe UI, sans-serif';
      ctx.textBaseline = 'middle';
      
      let text = r.file.name;
      const textWidth = ctx.measureText(text).width;
      
      if (textWidth > r.w - 8) {
        // Обрезаем текст
        text = text.substring(0, Math.floor(r.w / 6)) + '...';
      }
      ctx.fillText(text, r.x + 4, r.y + r.h / 2);
    }
  });

  // Рисуем рамку наведения (hover)
  if (hoveredRect) {
    ctx.strokeStyle = '#fff';
    ctx.lineWidth = 2;
    ctx.strokeRect(hoveredRect.x + 1, hoveredRect.y + 1, hoveredRect.w - 2, hoveredRect.h - 2);
  }

  // Рисуем рамку выбора (select)
  if (selectedRect) {
    ctx.strokeStyle = 'var(--cyan)';
    ctx.lineWidth = 3;
    ctx.strokeRect(selectedRect.x + 1, selectedRect.y + 1, selectedRect.w - 2, selectedRect.h - 2);
  }
}

// Выбор цвета блока в зависимости от расширения
function getFileColor(ext) {
  switch (ext) {
    // Видео
    case 'mp4': case 'mkv': case 'avi': case 'mov': case 'wmv':
      return '#8b5cf6'; // Фиолетовый
    // Архивы
    case 'zip': case 'rar': case '7z': case 'tar': case 'gz':
      return '#f59e0b'; // Оранжевый
    // Музыка
    case 'mp3': case 'wav': case 'flac': case 'ogg':
      return '#06b6d4'; // Циан
    // Изображения
    case 'jpg': case 'jpeg': case 'png': case 'gif': case 'webp': case 'svg':
      return '#10b981'; // Зеленый
    // Системные и исполняемые
    case 'exe': case 'msi': case 'sys': case 'dll':
      return '#f43f5e'; // Розовый/Красный
    // Документы
    case 'pdf': case 'doc': case 'docx': case 'xls': case 'xlsx': case 'ppt': case 'pptx':
      return '#3b82f6'; // Синий
    default:
      return '#4b5563'; // Серый для остальных
  }
}

// Логика Установщика программ
let installerApps = [];

function initInstallerLogic() {
  const btnRefresh = document.getElementById('btn-refresh-installer');
  
  btnRefresh.addEventListener('click', loadInstallerApps);

  // Автозагрузка при клике на таб
  document.querySelector('[data-tab="installer"]').addEventListener('click', () => {
    if (installerApps.length === 0) {
      loadInstallerApps();
    }
  });
}

async function loadInstallerApps() {
  const loader = document.getElementById('installer-loader');
  const grid = document.getElementById('installer-grid');

  loader.classList.remove('hidden');
  grid.classList.add('hidden');

  try {
    installerApps = await invoke('get_installer_apps');
    grid.innerHTML = '';

    if (installerApps.length === 0) {
      grid.innerHTML = `<p style="grid-column: span 2; text-align: center; color: var(--text-muted);">Установщики не сконфигурированы.</p>`;
      return;
    }

    installerApps.forEach(app => {
      const card = document.createElement('div');
      card.className = 'installer-card';
      
      const badgeClass = app.is_file_present ? 'badge-present' : 'badge-absent';
      const badgeText = app.is_file_present ? 'Файл найден' : 'Файл отсутствует';
      const btnText = app.is_file_present ? 'Установить' : 'Как добавить?';
      const btnClass = app.is_file_present ? 'btn-primary' : 'btn-secondary';
      const btnStyle = app.is_file_present ? '' : 'background-color: rgba(255,255,255,0.05); color: var(--text-muted); border: 1px solid var(--border-color);';

      card.innerHTML = `
        <div class="installer-card-header">
          <span class="installer-app-name">${app.name}</span>
          <span class="badge ${badgeClass}">${badgeText}</span>
        </div>
        <p class="installer-app-desc">${app.description}</p>
        <div class="installer-card-footer">
          <span class="installer-file-info">${app.file}</span>
          <button class="btn ${btnClass} btn-install-app" ${app.is_file_present ? '' : 'data-action="guide"'} style="${btnStyle}">${btnText}</button>
        </div>
      `;

      // Привязка клика к кнопке
      const btn = card.querySelector('.btn-install-app');
      btn.addEventListener('click', () => {
        if (app.is_file_present) {
          runAppInstaller(app, btn);
        } else {
          showModal("Инструкция по добавлению", 
            `Чтобы установить эту программу, скачайте её установщик (файл "${app.file}") и положите его в папку "installers" рядом с исполняемым файлом WinOptimizer.\n\nЗатем обновите список.`, 
            "ℹ️"
          );
        }
      });

      grid.appendChild(card);
    });

  } catch (err) {
    console.error(err);
    grid.innerHTML = `<p style="grid-column: span 2; color: var(--red); text-align: center;">Не удалось загрузить список установщиков: ${err}</p>`;
  } finally {
    loader.classList.add('hidden');
    grid.classList.remove('hidden');
  }
}

async function runAppInstaller(app, buttonElement) {
  // Меняем состояние кнопки
  const originalText = buttonElement.textContent;
  buttonElement.textContent = "Установка...";
  buttonElement.disabled = true;
  buttonElement.style.opacity = '0.6';

  try {
    await invoke('run_installer', { fileName: app.file, args: app.args });
    showModal("Установка завершена", `Программа ${app.name} была успешно установлена в фоновом режиме!`, "✅");
  } catch (err) {
    console.error(err);
    showModal("Ошибка установки", `Не удалось установить ${app.name}: ${err}`, "❌");
  } finally {
    buttonElement.textContent = originalText;
    buttonElement.disabled = false;
    buttonElement.style.opacity = '1';
  }
}

// Менеджер контекстного меню
let contextMenuItems = [];

function initContextMenuLogic() {
  const btnRefresh = document.getElementById('btn-refresh-contextmenu');
  const searchInput = document.getElementById('search-contextmenu');

  if (btnRefresh) {
    btnRefresh.addEventListener('click', loadContextMenuItems);
  }

  if (searchInput) {
    searchInput.addEventListener('input', () => {
      const query = searchInput.value.toLowerCase().trim();
      const filtered = contextMenuItems.filter(item => 
        item.name.toLowerCase().includes(query) || 
        item.registry_path.toLowerCase().includes(query)
      );
      renderContextMenu(filtered);
    });
  }

  // Автозагрузка при клике на таб
  const tabBtn = document.querySelector('[data-tab="contextmenu"]');
  if (tabBtn) {
    tabBtn.addEventListener('click', () => {
      if (contextMenuItems.length === 0) {
        loadContextMenuItems();
      }
    });
  }
}

async function loadContextMenuItems() {
  const loader = document.getElementById('contextmenu-loader');
  const dataBox = document.getElementById('contextmenu-data');

  if (loader) loader.classList.remove('hidden');
  if (dataBox) dataBox.classList.add('hidden');

  try {
    contextMenuItems = await invoke('get_context_menu_items');
    const countEl = document.getElementById('contextmenu-count');
    if (countEl) countEl.textContent = contextMenuItems.length;
    renderContextMenu(contextMenuItems);
  } catch (err) {
    console.error(err);
    const body = document.getElementById('contextmenu-list-body');
    if (body) body.innerHTML = `<tr><td colspan="3" style="color: var(--red); text-align: center;">Не удалось загрузить элементы: ${err}</td></tr>`;
  } finally {
    if (loader) loader.classList.add('hidden');
    if (dataBox) dataBox.classList.remove('hidden');
  }
}

function renderContextMenu(items) {
  const body = document.getElementById('contextmenu-list-body');
  if (!body) return;
  body.innerHTML = '';

  if (items.length === 0) {
    body.innerHTML = `<tr><td colspan="3" style="text-align: center; color: var(--text-muted);">Элементы не найдены</td></tr>`;
    return;
  }

  items.forEach(item => {
    const tr = document.createElement('tr');
    tr.innerHTML = `
      <td>
        <div class="file-name-cell">
          <span class="file-name-title">${item.name}</span>
        </div>
      </td>
      <td style="font-family: monospace; font-size: 0.8rem; color: var(--text-muted); word-break: break-all;">${item.registry_path}</td>
      <td style="text-align: center;">
        <label class="switch">
          <input type="checkbox" class="contextmenu-toggle" data-id="${item.id}" ${item.is_enabled ? 'checked' : ''}>
          <span class="slider"></span>
        </label>
      </td>
    `;

    // Привязка события переключения к чекбоксу
    const toggle = tr.querySelector('.contextmenu-toggle');
    if (toggle) {
      toggle.addEventListener('change', async (e) => {
        const enable = e.target.checked;
        try {
          await invoke('toggle_context_menu', { item: item, enable: enable });
          // Обновляем локальный элемент в списке, чтобы при повторной отрисовке сохранился статус
          item.is_enabled = enable;
          // Обновляем registry_path, так как бэкенд переименовал ключ (добавил/убрал минус)
          const parts = item.registry_path.split('\\');
          const lastName = parts[parts.length - 1];
          const cleanName = lastName.startsWith('-') ? lastName.substring(1) : lastName;
          const newLastName = enable ? cleanName : `-${cleanName}`;
          parts[parts.length - 1] = newLastName;
          item.registry_path = parts.join('\\');
        } catch (err) {
          console.error(err);
          e.target.checked = !enable; // Откат
          showModal("Ошибка", `Не удалось изменить статус элемента контекстного меню: ${err}`, "❌");
        }
      });
    }

    body.appendChild(tr);
  });
}

