CREATE UNIQUE INDEX IF NOT EXISTS idx_users_assigned_seat_unique
ON users(assigned_seat_id)
WHERE assigned_seat_id IS NOT NULL;
