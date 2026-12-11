import { useEffect, type Dispatch, type SetStateAction } from 'react';
import { getLabel } from '../types/game';
import type { GameState } from '../types/game';
import { getThemeColors, tickGameDay } from '../services/tauriApi';
import { loadCachedDatasetAsset } from '../services/datasetAssetCache';
import { datasetFullImagePath } from '../utils/assets';

interface UseGameEffectsOptions {
  gameState: GameState | null;
  setGameState: Dispatch<SetStateAction<GameState | null>>;
  setMessage: (message: string) => void;
  setMarketSort: (sort: 'name' | 'price' | 'owned' | 'availability') => void;
  setPlayerImage: (image: string) => void;
}

export const useGameEffects = ({
  gameState,
  setGameState,
  setMessage,
  setMarketSort,
  setPlayerImage,
}: UseGameEffectsOptions) => {
  useEffect(() => {
    if (!gameState) return;
    getThemeColors()
      .then((colors) => {
        for (const [elementId, color] of Object.entries(colors)) {
          document.documentElement.style.setProperty(`--${elementId.replaceAll('_', '-')}`, color);
        }
      })
      .catch((error) => setMessage(String(error)));
  }, [gameState?.dataset_path, setMessage]);

  useEffect(() => {
    if (!gameState || gameState.time_speed === 'Paused' || gameState.pending_alerts.length > 0) return;
    const interval = gameState.time_speed === 'OneDayEveryFiveSec' ? 5000
      : gameState.time_speed === 'OneWeekPerSec' ? 1000 / 7 : 1000;
    const timer = setInterval(() => tickGameDay().then(setGameState).catch((error) => setMessage(String(error))), interval);
    return () => clearInterval(timer);
  }, [gameState?.time_speed, gameState?.pending_alerts.length, setGameState, setMessage]);

  useEffect(() => {
    if (!gameState) return;
    const configuredSort = getLabel(gameState.catalog, 'market_default_sort', 'price');
    if (configuredSort === 'name' || configuredSort === 'price' || configuredSort === 'owned' || configuredSort === 'availability') {
      setMarketSort(configuredSort);
    }
  }, [gameState?.catalog, setMarketSort]);

  useEffect(() => {
    if (!gameState) return;
    if (gameState.player.portrait_data_url) {
      setPlayerImage(gameState.player.portrait_data_url);
      return;
    }
    const configured = gameState.catalog.player_characteristics
      .find((entry) => entry.id === 'picture_file')?.name?.trim();
    if (!configured) {
      setPlayerImage('/img/race_driver_grey.jpeg');
      return;
    }
    loadCachedDatasetAsset(
      datasetFullImagePath(configured),
      `${gameState.dataset_path}:${datasetFullImagePath(configured)}`,
    )
      .then(setPlayerImage)
      .catch(() => setPlayerImage('/img/race_driver_grey.jpeg'));
  }, [gameState?.catalog, gameState?.dataset_path, gameState?.player.portrait_data_url, setPlayerImage]);
};
