-- #301: explicitly grant use of a toon or record its ownership for an account.
-- Starts empty. Review rules, inventory and public content do not change.
CREATE TABLE IF NOT EXISTS `user_toon_grants` (
  `user_id` CHAR(36) NOT NULL,
  `toon_id` VARCHAR(64) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
  `access` ENUM('use', 'owner') NOT NULL,
  PRIMARY KEY (`user_id`, `toon_id`),
  CONSTRAINT `user_toon_grants_user_fk` FOREIGN KEY (`user_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;
