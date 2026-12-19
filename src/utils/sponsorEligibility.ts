import type { GameCatalog, GameState, SponsorData } from '../types/game';

interface PositionCarRule {
  low: number;
  high: number;
  carId: string;
}

function parsePositionCars(raw?: string): PositionCarRule[] {
  const rules: PositionCarRule[] = [];
  for (const item of String(raw || '').split(';')) {
    const entry = item.trim();
    const separator = entry.indexOf(':');
    if (separator <= 0) continue;
    const positions = entry.slice(0, separator).trim();
    const carId = entry.slice(separator + 1).trim();
    if (!carId) continue;
    if (positions.includes('-')) {
      const [start, end] = positions.split('-', 2).map((value) => Number(value.trim()));
      if (!Number.isFinite(start) || !Number.isFinite(end)) continue;
      const low = Math.max(1, Math.min(start, end));
      const high = Math.max(start, end);
      rules.push({ low, high, carId });
    } else {
      const position = Number(positions);
      if (Number.isFinite(position) && position > 0) {
        rules.push({ low: position, high: position, carId });
      }
    }
  }
  return rules;
}

function historyDefinitionId(gameState: GameState, catalog: GameCatalog, objectId: string): string {
  if (catalog.objects.some((object) => object.id === objectId)) return objectId;
  const owned = gameState.player.inventory.find((object) => object.id === objectId);
  if (owned) return owned.definition_id;
  return objectId.replace(/_\d+$/, '');
}

export function sponsorFeederAllowed(
  sponsor: SponsorData,
  gameState: GameState,
  catalog: GameCatalog,
): boolean {
  const feederChampionship = String(sponsor.feeder_championship_id || '').trim();
  if (!feederChampionship) {
    if (!sponsor.feeder_win_required) return true;
    return (gameState.achievement_history || []).some((record) =>
      record.win && (!sponsor.maximum_feeder_level || record.level <= sponsor.maximum_feeder_level));
  }
  const feederCar = String(sponsor.feeder_car_object_id || '').trim();
  const rules = parsePositionCars(sponsor.feeder_position_car_object_ids);
  const eventChampionship = new Map(
    catalog.events
      .filter((event) => Boolean((event.quest_id || '').trim()))
      .map((event) => [event.id, event.quest_id.trim()]),
  );
  const championshipCars = new Map<string, Set<string>>();
  for (const history of gameState.event_history || []) {
    const championshipId = eventChampionship.get(history.event_id);
    if (!championshipId || !history.object_id) continue;
    const definitionId = historyDefinitionId(gameState, catalog, history.object_id);
    if (!championshipCars.has(championshipId)) championshipCars.set(championshipId, new Set());
    championshipCars.get(championshipId)?.add(definitionId);
  }
  const championshipMatches = (gameState.achievement_history || [])
    .filter((record) => record.championship_id === feederChampionship)
    .map((record) => ({
      position: record.position,
      carMatches: !feederCar || Boolean(championshipCars.get(feederChampionship)?.has(feederCar)),
    }));
  const matches = championshipMatches.length > 0
    ? championshipMatches
    : (gameState.event_history || [])
      .filter((history) => {
        if (history.player_position !== 1) return false;
        const championshipId = eventChampionship.get(history.event_id);
        if (championshipId !== feederChampionship) return false;
        const definitionId = historyDefinitionId(gameState, catalog, history.object_id || '');
        return !feederCar || definitionId === feederCar;
      })
      .map(() => ({ position: 1, carMatches: true }));
  return matches.some((match) => match.carMatches
    && (rules.length === 0
      || rules.some((rule) => match.position >= rule.low && match.position <= rule.high)));
}
