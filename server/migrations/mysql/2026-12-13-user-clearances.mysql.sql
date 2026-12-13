-- #1247: a clearance rule on the account, set by an admin at the user. A row is the rule switched on; deleting it
-- switches it off. 'paid' = may run paid services registered through a driver (gen-AI services, a rented GPU).
-- Starts empty: nobody runs a paid spore until an admin clears them.
CREATE TABLE IF NOT EXISTS `user_clearances` (
  `user_id` CHAR(36) NOT NULL,
  `clearance` ENUM('paid') NOT NULL,
  `granted_at` DATETIME NOT NULL,
  `granted_by` VARCHAR(255) NOT NULL DEFAULT '',
  PRIMARY KEY (`user_id`, `clearance`),
  CONSTRAINT `user_clearances_user_fk` FOREIGN KEY (`user_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;
